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

//! Paths written in a manifest: relative, with forward slashes.

use std::fmt;

use crate::fields::key;
use crate::message::{Id, Message};
use crate::shown::Shown;

/// A path in `files`, `profiles` or `main`: relative, forward slashes, never `..`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilePath(String);

impl FilePath {
    /// Checks `text` as a path inside the project that stays inside it.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` breaks.
    pub fn parse(text: &str) -> Result<Self, PathError> {
        check_relative(text)?;
        if text.split('/').any(|segment| segment == "..") {
            return Err(PathError::Parent);
        }
        let tidy = tidy(text);
        if !tidy.is_empty()
            && tidy
                .split('/')
                .any(|segment| segment.is_empty() || segment == ".")
        {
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

impl fmt::Display for FilePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A dependency or override path: relative, forward slashes, and may climb out with `..`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DependencyPath(String);

impl DependencyPath {
    /// Checks `text` as a path to another project.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` breaks.
    pub fn parse(text: &str) -> Result<Self, PathError> {
        check_relative(text)?;
        Ok(Self(text.to_owned()))
    }

    /// The path as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DependencyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn check_relative(text: &str) -> Result<(), PathError> {
    if text.is_empty() {
        return Err(PathError::Empty);
    }
    if text.contains('\\') {
        return Err(PathError::Backslash);
    }
    if text.chars().any(char::is_control) {
        return Err(PathError::Control);
    }
    // Each leading `./` is dropped when the path is used, so the rest is what must be relative.
    let text = without_dot_slash(text);
    let bytes = text.as_bytes();
    let has_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if text.starts_with('/') || has_drive {
        return Err(PathError::Absolute);
    }
    Ok(())
}

/// `path` without its leading `./` segments, which only name the project root.
fn without_dot_slash(mut path: &str) -> &str {
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path
}

/// `path` as it is used: leading `./` segments and a trailing `/` dropped, and `.` read as the
/// project root, which is empty.
pub(crate) fn tidy(path: &str) -> &str {
    let path = without_dot_slash(path);
    let path = path.strip_suffix('/').unwrap_or(path);
    if path == "." { "" } else { path }
}

/// The rule a manifest path breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// The path is empty.
    Empty,
    /// The path uses `\`.
    Backslash,
    /// The path starts at a root or a drive.
    Absolute,
    /// The path has a `..` segment.
    Parent,
    /// The path holds a control character, such as a line break.
    Control,
    /// The path has a `.` or empty segment past its start, or, where a plain path is needed, a
    /// leading `./` or a trailing `/`.
    Untidy,
}

impl PathError {
    /// What is wrong with `path`, as written, and how to fix it.
    #[must_use]
    pub fn explain(self, path: &str) -> Message {
        let rule = match self {
            Self::Empty => return Message::new(Id::FieldEmpty).with("field", key(path)),
            Self::Backslash => Id::RuleBackslash,
            Self::Absolute => Id::RuleAbsolute,
            Self::Parent => Id::RuleParent,
            Self::Control => Id::RuleControl,
            Self::Untidy => Id::RuleUntidy,
        };
        Message::new(Id::BadPath)
            .with("path", Shown(path))
            .with("rule", Message::new(rule))
    }
}

#[cfg(test)]
mod tests {
    use super::{DependencyPath, FilePath, PathError};

    #[test]
    fn file_path_accepts_files_and_folders() {
        for text in [
            "include",
            "include/",
            "build/out/fx.lib",
            "./README.md",
            "a..b",
            ".",
            "./",
        ] {
            assert_eq!(
                FilePath::parse(text).map(|p| p.to_string()),
                Ok(text.to_owned())
            );
        }
    }

    #[test]
    fn file_path_rejects_escaping_and_foreign_paths() {
        let cases = [
            ("", PathError::Empty),
            ("lib\\fx.lib", PathError::Backslash),
            ("/etc/passwd", PathError::Absolute),
            ("C:/lib", PathError::Absolute),
            ("..", PathError::Parent),
            ("../secret", PathError::Parent),
            ("lib/../../secret", PathError::Parent),
            ("a\n0000  c", PathError::Control),
            ("lib/\tfx.lib", PathError::Control),
            (".//etc/passwd", PathError::Absolute),
            ("././C:/lib", PathError::Absolute),
            ("lib/./fx.lib", PathError::Untidy),
            ("lib//fx.lib", PathError::Untidy),
            ("lib//", PathError::Untidy),
        ];
        for (text, expected) in cases {
            assert_eq!(FilePath::parse(text), Err(expected), "{text}");
        }
    }

    #[test]
    fn dependency_path_may_climb_out_but_stays_relative() {
        assert!(DependencyPath::parse("../engine").is_ok());
        assert_eq!(DependencyPath::parse("/engine"), Err(PathError::Absolute));
        assert_eq!(
            DependencyPath::parse("..\\engine"),
            Err(PathError::Backslash)
        );
    }
}
