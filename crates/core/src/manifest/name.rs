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

//! Package names: `@owner/name`, each part lowercase `a-z`, `0-9` and `-`.

use std::fmt;

use crate::fsname::is_windows_device;
use crate::message::{Id, Message};
use crate::shown::Shown;

/// The longest an owner or a name may be, in characters.
const MAX_PART: usize = 64;

/// Splits `@owner/name@rest` at the `@` after the name, which starts with its own `@`; `None`
/// when there is no second `@`.
pub(crate) fn split_at_version(text: &str) -> Option<(&str, &str)> {
    let at = text.get(1..)?.find('@')? + 1;
    Some((&text[..at], &text[at + 1..]))
}

/// A checked package name, `@owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageName {
    owner: String,
    name: String,
}

impl PackageName {
    /// A package name like `text`, to suggest: `text` made right, with the owner `you` when it
    /// has none.
    #[must_use]
    pub fn like(text: &str) -> String {
        example(text)
    }

    /// Checks `text` against the spec's rules for package names.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` breaks.
    pub fn parse(text: &str) -> Result<Self, NameError> {
        let rest = text.strip_prefix('@').ok_or(NameError::NoScope)?;
        let (owner, name) = rest.split_once('/').ok_or(NameError::NoSlash)?;
        check_part(owner)?;
        check_part(name)?;
        Ok(Self {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    /// The owner, without the `@`.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The name after the owner.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for PackageName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@{}/{}", self.owner, self.name)
    }
}

fn check_part(part: &str) -> Result<(), NameError> {
    if part.is_empty() {
        return Err(NameError::EmptyPart);
    }
    if let Some(character) = part
        .chars()
        .find(|c| !matches!(c, 'a'..='z' | '0'..='9' | '-'))
    {
        return Err(NameError::Character(character));
    }
    // Every allowed character is ASCII, so bytes count characters here.
    if part.len() > MAX_PART {
        return Err(NameError::TooLong);
    }
    if part.starts_with('-') || part.ends_with('-') {
        return Err(NameError::EdgeHyphen);
    }
    if part.contains("--") {
        return Err(NameError::DoubleHyphen);
    }
    // Each part becomes a folder under `.paks/`, which Windows can't create for a device name.
    if is_windows_device(part) {
        return Err(NameError::Device);
    }
    Ok(())
}

/// The rule a package name breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    /// It doesn't start with `@`.
    NoScope,
    /// It has no `/` between owner and name.
    NoSlash,
    /// The owner or the name is empty.
    EmptyPart,
    /// A character other than lowercase `a-z`, `0-9` or `-`.
    Character(char),
    /// The owner or the name is longer than 64 characters.
    TooLong,
    /// The owner or the name starts or ends with `-`.
    EdgeHyphen,
    /// The owner or the name has `--`.
    DoubleHyphen,
    /// The owner or the name is one Windows keeps for a device, such as `con` or `com1`.
    Device,
}

impl NameError {
    /// What is wrong with `name`, as written, and what a good one looks like.
    #[must_use]
    pub fn explain(self, name: &str) -> Message {
        let bare = name.strip_prefix('@').unwrap_or(name);
        match self {
            Self::TooLong => Message::new(Id::NameTooLong)
                .with("name", Shown(name))
                .with("count", MAX_PART),
            Self::Device => Message::new(Id::NameDevice).with("name", Shown(name)).with(
                "part",
                Shown(
                    bare.split('/')
                        .find(|part| is_windows_device(part))
                        .unwrap_or(bare),
                ),
            ),
            _ => Message::new(Id::NameShape)
                .with("name", Shown(name))
                .with("example", example(bare)),
        }
    }
}

/// `name` made right: lowercase, any other character as `-`, `-` single and not at either end,
/// and the owner `you` when it has none.
fn example(name: &str) -> String {
    let (owner, name) = name.split_once('/').unwrap_or(("", name));
    let tidy = |part: &str| {
        let part: String = part
            .chars()
            .flat_map(char::to_lowercase)
            .map(|c| {
                if c.is_ascii_lowercase() || c.is_ascii_digit() {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        part.split('-')
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join("-")
    };
    let (owner, name) = (tidy(owner), tidy(name));
    let or = |part: String, default: &str| {
        if part.is_empty() {
            default.to_owned()
        } else {
            part
        }
    };
    format!("@{}/{}", or(owner, "you"), or(name, "project"))
}

#[cfg(test)]
mod tests {
    use super::{NameError, PackageName};

    #[test]
    fn parse_accepts_owner_and_name() {
        let name = PackageName::parse("@shawn/lib-nes2").expect("valid name");
        assert_eq!(name.owner(), "shawn");
        assert_eq!(name.name(), "lib-nes2");
        assert_eq!(name.to_string(), "@shawn/lib-nes2");
    }

    #[test]
    fn parse_rejects_each_broken_rule() {
        let long = format!("@{}/x", "a".repeat(65));
        let cases = [
            ("shawn/libnes", NameError::NoScope),
            ("@libnes", NameError::NoSlash),
            ("@/libnes", NameError::EmptyPart),
            ("@shawn/", NameError::EmptyPart),
            ("@Shawn/libnes", NameError::Character('S')),
            ("@shawn/lib_nes", NameError::Character('_')),
            ("@shawn/lib/nes", NameError::Character('/')),
            ("@shawn/libné", NameError::Character('é')),
            (long.as_str(), NameError::TooLong),
            ("@-shawn/libnes", NameError::EdgeHyphen),
            ("@shawn/libnes-", NameError::EdgeHyphen),
            ("@shawn/lib--nes", NameError::DoubleHyphen),
            ("@con/libnes", NameError::Device),
            ("@shawn/com1", NameError::Device),
        ];
        for (text, expected) in cases {
            assert_eq!(PackageName::parse(text), Err(expected), "{text}");
        }
    }

    #[test]
    fn a_bad_name_says_what_a_good_one_looks_like() {
        let cases = [
            (
                "libnes",
                "libnes isn't a package name; it should look like @you/libnes",
            ),
            (
                "@Shawn/Lib_NES",
                "@Shawn/Lib_NES isn't a package name; it should look like @shawn/lib-nes",
            ),
            (
                "@shawn/-lib--nes-",
                "@shawn/-lib--nes- isn't a package name; it should look like @shawn/lib-nes",
            ),
            (
                "@con/libnes",
                "@con/libnes can't be a package name: Windows keeps con for a device",
            ),
        ];
        for (text, expected) in cases {
            let error = PackageName::parse(text).expect_err(text);
            assert_eq!(error.explain(text).to_string(), expected);
        }
    }

    #[test]
    fn parse_accepts_parts_of_exactly_64_characters() {
        let text = format!("@{0}/{0}", "a".repeat(64));
        assert!(PackageName::parse(&text).is_ok());
    }
}
