// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
// Co-author:      Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Abhishek Mallepalli
// Copyright (c) 2026 Shawn Bullock
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to
// deal in the Software without restriction, including without limitation the
// rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
// sell copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
// FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
// IN THE SOFTWARE.

//! Writing the `.pak` zip and its package checksum.

#[cfg(test)]
mod tests;

use std::fmt;
use std::io::{Cursor, Write};

use sha2::{Digest, Sha256};
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, System, ZipWriter};

use crate::manifest::{FilePath, PathError, tidy};
use crate::message::{Id, Message, ToMessage, display_as_message};
use crate::problems::Problems;

/// A written `.pak`: the zip's bytes and the checksum `pak.lock` records for its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    /// The zip, ready to save as `<name>.pak`.
    pub bytes: Vec<u8>,
    /// Over the files rather than the zip's bytes.
    pub cksum: Cksum,
}

/// A package checksum, `sha256:` and 64 lowercase hex digits, as `pak.lock` records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cksum(String);

impl Cksum {
    const PREFIX: &str = "sha256:";

    /// Checks `text` as a package checksum; `None` when it isn't one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix(Self::PREFIX)?;
        let is_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        (hex.len() == 64 && hex.bytes().all(is_hex)).then(|| Self(text.to_owned()))
    }

    /// The checksum as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Cksum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A plain path to a file, relative to a root: no leading `./`, no trailing `/`, and no `.`,
/// `..` or empty segment. Every path inside a `.pak`, and every file a project listing names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArchivePath(String);

impl ArchivePath {
    /// Checks `text` as a plain file path.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` breaks.
    pub fn parse(text: &str) -> Result<Self, PathError> {
        FilePath::parse(text)?;
        if tidy(text) != text {
            return Err(PathError::Untidy);
        }
        Ok(Self(text.to_owned()))
    }

    /// The path as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ArchivePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why a `.pak` could not be written.
#[derive(Debug)]
pub enum WriteError {
    /// Archive paths given to two or more files, each named once.
    Shared(Problems<SharedPath>),
    /// The zip library refused an entry.
    Zip(ZipError),
}

/// An archive path given to two or more files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedPath(pub ArchivePath);

/// Packing names the files that would land on one path, with where each comes from, before it
/// writes; one reaching the writer is pak's own fault, with nothing for the person to fix.
impl ToMessage for SharedPath {
    fn to_message(&self) -> Message {
        Message::new(Id::CantBuild)
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shared(paths) => paths.fmt(f),
            Self::Zip(_) => Message::new(Id::CantBuild).fmt(f),
        }
    }
}

display_as_message!(SharedPath);

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Shared(paths) => Some(paths),
            Self::Zip(cause) => Some(cause),
        }
    }
}

impl From<ZipError> for WriteError {
    fn from(cause: ZipError) -> Self {
        Self::Zip(cause)
    }
}

impl From<std::io::Error> for WriteError {
    fn from(cause: std::io::Error) -> Self {
        Self::Zip(ZipError::Io(cause))
    }
}

/// Writes the `.pak` for files given as archive path and contents, in any order.
///
/// Unchanged files give the same bytes on any machine, so a committed `.pak` changes only
/// when its contents do.
///
/// # Errors
///
/// Names every archive path that two files share.
pub fn write(files: &[(&ArchivePath, &[u8])]) -> Result<Archive, WriteError> {
    let mut files = files.to_vec();
    files.sort_by(|a, b| a.0.cmp(b.0));
    let mut shared: Vec<SharedPath> = Vec::new();
    for pair in files.windows(2).filter(|pair| pair[0].0 == pair[1].0) {
        if shared.last().is_none_or(|last| last.0 != *pair[0].0) {
            shared.push(SharedPath(pair[0].0.clone()));
        }
    }
    Problems::unless_empty(shared).map_err(WriteError::Shared)?;

    // Nothing comes from the machine: the time, host and mode are fixed.
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::DEFAULT)
        .system(System::Unix)
        .unix_permissions(0o644);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new())).set_auto_large_file();
    for (path, bytes) in &files {
        zip.start_file(path.as_str(), options)?;
        zip.write_all(bytes)?;
    }
    Ok(Archive {
        bytes: zip.finish()?.into_inner(),
        cksum: cksum(&files),
    })
}

/// The package checksum `pak.lock` records, spec → Installed files, for files given as archive
/// path and contents in any order, so a project, a `.pak` and an install folder holding the same
/// files give the same checksum.
#[must_use]
pub fn cksum(files: &[(&ArchivePath, &[u8])]) -> Cksum {
    let mut files = files.to_vec();
    files.sort_by(|a, b| a.0.cmp(b.0));
    let mut listing = Sha256::new();
    for (path, bytes) in &files {
        listing.update(format!("{:x}  {}\n", Sha256::digest(bytes), path.as_str()));
    }
    Cksum(format!("{}{:x}", Cksum::PREFIX, listing.finalize()))
}
