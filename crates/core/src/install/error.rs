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

//! What unpacking reports when a `.pak` is unsafe to install.

use crate::manifest::{PackageName, PathError};
use crate::message::{Id, Message, ToMessage};
use crate::pack::{self, ArchivePath};

/// Every reason a `.pak` can't be unpacked: problems with single entries in archive order, then
/// problems between entries.
pub type Error = crate::problems::Problems<Problem>;

/// Every peer dependency the project's chosen packages cannot share.
pub type PeerError = crate::problems::Problems<PeerProblem>;

/// A peer the project has not chosen, or whose chosen version does not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerProblem {
    /// A package needs a peer absent from the project's own dependencies.
    Missing {
        /// The package that requires the peer.
        package: PackageName,
        /// The peer's package name or GitHub source.
        peer: String,
    },
    /// The project's chosen version does not meet the peer's requirement.
    Conflict(crate::resolve::Problem),
}

impl ToMessage for PeerProblem {
    fn to_message(&self) -> Message {
        match self {
            Self::Missing { package, peer } => Message::new(Id::MissingPeer)
                .with("package", package.name())
                .with("peer", peer.as_str()),
            Self::Conflict(problem) => problem.to_message(),
        }
    }
}

impl PeerProblem {
    /// The command that supplies the peer or accepts its version conflict.
    #[must_use]
    pub fn resolve(&self) -> Option<Message> {
        match self {
            Self::Missing { peer, .. } => {
                Some(Message::new(Id::InstallPackage).with("package", peer.as_str()))
            }
            Self::Conflict(problem) => problem.resolve(),
        }
    }
}

/// One reason a `.pak` can't be unpacked. Entry names come from the archive as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The archive is larger than the limit per package.
    PackageTooLarge {
        /// The archive's size in bytes.
        size: u64,
        /// The limit in bytes.
        limit: u64,
    },
    /// The archive isn't a zip the reader can list.
    NotZip {
        /// What the reader found wrong.
        cause: String,
    },
    /// The archive lists more entries than the limit.
    TooManyEntries {
        /// The entries listed.
        count: usize,
        /// The limit.
        limit: usize,
    },
    /// An entry with `..`, an absolute path or a drive letter.
    Escapes {
        /// The entry's name.
        name: String,
    },
    /// An entry whose name isn't a plain path for another reason.
    BadPath {
        /// The entry's name.
        name: String,
        /// The rule it breaks.
        cause: PathError,
    },
    /// A symbolic link.
    Link {
        /// The entry's name.
        name: String,
    },
    /// An entry that is no file, folder or link, such as a device.
    Special {
        /// The entry's name.
        name: String,
    },
    /// An entry aimed at a `.git` folder or file, which git would read as its own.
    Git {
        /// The entry's name.
        name: String,
    },
    /// An entry with a name Windows keeps for a device, which can't be created there.
    Device {
        /// The entry's name.
        name: String,
    },
    /// A file larger than the limit per file.
    FileTooLarge {
        /// The file.
        path: ArchivePath,
        /// Its size in bytes, as the listing gives it.
        size: u64,
        /// The limit in bytes.
        limit: u64,
    },
    /// Files that unpack to more than the limit in total.
    TotalTooLarge {
        /// Their size in bytes, as the listing gives it.
        size: u64,
        /// The limit in bytes.
        limit: u64,
    },
    /// One name given to two entries.
    Twice {
        /// The name.
        name: String,
    },
    /// Paths that differ only by case, which are one file on macOS or Windows, or by how an
    /// accented letter is written, which are one file on macOS.
    CaseClash {
        /// The paths, sorted.
        paths: Vec<ArchivePath>,
    },
    /// A file whose path another entry also uses as a folder.
    FileAndFolder {
        /// The file.
        path: ArchivePath,
    },
    /// A file that unpacks to more or fewer bytes than the listing gave.
    WrongSize {
        /// The file.
        path: ArchivePath,
    },
    /// A file encrypted, or compressed some way other than `pak it` writes.
    Unsupported {
        /// The entry's name.
        name: String,
    },
    /// An entry the reader could not unpack.
    Damaged {
        /// The entry's name.
        name: String,
        /// What the reader found wrong.
        cause: String,
    },
}

impl Problem {
    /// The warning for a name `--allow-fsnames` permits; no other problem is permitted.
    #[must_use]
    pub fn name_warning(&self) -> Option<Message> {
        match self {
            Self::CaseClash { paths } => Some(
                pack::Problem::CaseClash {
                    paths: paths.clone(),
                }
                .to_message(),
            ),
            Self::Device { name } => Some(Message::new(Id::DeviceName).with("path", name.as_str())),
            _ => None,
        }
    }

    /// Whether the archive is broken, rather than built to do harm or too big: a copy that went
    /// wrong on the way, which a fresh copy fixes.
    #[must_use]
    pub fn is_damage(&self) -> bool {
        matches!(
            self,
            Self::NotZip { .. }
                | Self::Twice { .. }
                | Self::WrongSize { .. }
                | Self::Unsupported { .. }
                | Self::Damaged { .. }
        )
    }

    /// Whether the archive is over one of the install limits.
    #[must_use]
    pub fn is_too_big(&self) -> bool {
        matches!(
            self,
            Self::PackageTooLarge { .. }
                | Self::TooManyEntries { .. }
                | Self::FileTooLarge { .. }
                | Self::TotalTooLarge { .. }
        )
    }
}

/// Why a `.pak` can't be read for installing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The archive is unsafe to unpack.
    Unsafe(Error),
    /// The archive holds no `.pak.json`.
    NoManifest,
    /// Its `.pak.json` breaks a rule of the format.
    Manifest(crate::manifest::Error),
    /// Its `.pak.json` has no `name` or no `version`.
    Unnamed,
}

impl ReadError {
    fn has_only_fsnames(&self) -> bool {
        matches!(self, Self::Unsafe(error)
            if !error.problems().is_empty()
                && error.problems().iter().all(|problem| matches!(problem,
                    Problem::CaseClash { .. } | Problem::Device { .. })))
    }

    /// Whether the archive is only over one of the install limits, which a fresh copy won't fix.
    fn is_too_big(&self) -> bool {
        matches!(self, Self::Unsafe(error)
            if !error.problems().iter().any(Problem::is_damage)
                && error.problems().iter().any(Problem::is_too_big))
    }

    /// What is wrong with `file`, the package as the person named it: too big, or else damaged
    /// or unsafe. Nothing from the archive is shown, so nothing in it can reach the terminal.
    #[must_use]
    pub fn explain(&self, file: &str) -> Message {
        let id = if self.is_too_big() {
            Id::TooBig
        } else if self.has_only_fsnames() {
            Id::Fsnames
        } else {
            Id::DamagedOrUnsafe
        };
        Message::new(id).with("file", file)
    }

    /// The next step: a fresh copy, unless the package is only too big.
    #[must_use]
    pub fn resolve(&self, file: &str) -> Option<Message> {
        if self.has_only_fsnames() {
            return Some(Message::new(Id::InstallAllowNames).with("file", file));
        }
        (!self.is_too_big()).then(|| Message::new(Id::FreshCopy).with("file", file))
    }
}
