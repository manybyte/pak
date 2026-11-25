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

//! What choosing files reports when the packing list can't be packed.

use super::ArchivePath;
use crate::fields::key;
use crate::manifest::{DependencyPath, FilePath};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};

/// Every problem that stopped the files from being chosen: bad patterns or `.pak` file
/// dependencies, missing files sorted by path, then clashes.
pub type Error = crate::problems::Problems<Problem>;

/// One reason the packing list can't be packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A listed file or folder is not in the project.
    Missing(Missing),
    /// Two or more files would land on one archive path.
    SamePlace {
        /// The archive path.
        archive_path: ArchivePath,
        /// Each file that would land there, sorted by project path.
        sources: Vec<Placement>,
    },
    /// Archive paths that differ only by case, which are one file on macOS or Windows, or by
    /// how an accented letter is written, which are one file on macOS.
    CaseClash {
        /// The paths, sorted.
        paths: Vec<ArchivePath>,
    },
    /// A file at a path another file's folder also takes.
    FileAndFolder {
        /// The file.
        path: ArchivePath,
    },
    /// An archive path with a name Windows keeps for a device, which can't be created there.
    Device {
        /// The archive path.
        path: ArchivePath,
    },
    /// A dependency on a `.pak` file, which nobody installing the package has.
    FileDependency {
        /// The package being packed, without its owner.
        package: String,
        /// The file, as written after `file:`.
        path: DependencyPath,
    },
    /// An `exclude` pattern that isn't a glob.
    Pattern {
        /// The pattern as written.
        pattern: String,
        /// What is wrong with it.
        cause: globset::ErrorKind,
    },
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::Missing(missing) => Message::new(Id::FilesMissing)
                .with("count", 1_u64)
                .detail(missing.to_message()),
            Self::SamePlace {
                archive_path,
                sources,
            } => sources.iter().fold(
                Message::new(Id::SamePlace)
                    .with("count", sources.len())
                    .with("path", archive_path.as_str()),
                |message, placed| {
                    message.detail(if placed.is_moved {
                        Message::new(Id::PlacedMoved)
                            .with("path", placed.source.as_str())
                            .with("target", archive_path.as_str())
                    } else {
                        Message::new(Id::Placed).with("path", placed.source.as_str())
                    })
                },
            ),
            Self::CaseClash { paths } => Message::new(Id::OneFile).with(
                "paths",
                Value::list(paths.iter().map(ArchivePath::as_str), Join::And),
            ),
            Self::FileAndFolder { path } => {
                Message::new(Id::FileAndFolder).with("path", path.as_str())
            }
            Self::Device { path } => Message::new(Id::DeviceName).with("path", path.as_str()),
            Self::FileDependency { package, path } => Message::new(Id::LocalFile)
                .with("package", package.as_str())
                .with("file", path.as_str()),
            Self::Pattern { pattern, .. } => {
                Message::new(Id::BadPattern).with("pattern", key(pattern))
            }
        }
    }
}

/// A listed file or folder the project doesn't have, shown as `path (where it is listed)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Missing {
    /// The path as listed.
    pub path: FilePath,
    /// Where it is listed.
    pub listed: Listed,
}

impl ToMessage for Missing {
    fn to_message(&self) -> Message {
        Message::new(Id::MissingFile)
            .with("path", self.path.as_str())
            .with("listed", self.listed.to_message())
    }
}

/// A project file a listing put on an archive path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    /// Where it is in the project.
    pub source: ArchivePath,
    /// Whether `to` moved it there.
    pub is_moved: bool,
}

/// Where a file is listed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Listed {
    /// In `files`, or the standard folders when there is no `files`.
    Files,
    /// In the named profile.
    Profile(String),
}

impl ToMessage for Listed {
    fn to_message(&self) -> Message {
        match self {
            Self::Files => Message::new(Id::ListedInFiles),
            Self::Profile(name) => Message::new(Id::ListedInProfile).with("profile", name.as_str()),
        }
    }
}

display_as_message!(Problem, Missing, Listed);
