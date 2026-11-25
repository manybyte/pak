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

//! How names land on the file systems a project is used on: which name git reads as `.git`,
//! which name Windows reads as a device, and which names macOS or Windows read as one file.

use unicode_normalization::UnicodeNormalization;

/// Whether git takes `name`, one segment of a path, for `.git` on some file system. Git's own
/// `is_ntfs_dotgit` and `is_hfs_dotgit` read it so.
pub(crate) fn is_git_name(name: &str) -> bool {
    let name = fold(name);
    name == ".git" || name == "git~1"
}

/// Whether any segment of `path` is one git takes for `.git`.
pub(crate) fn has_git_name(path: &str) -> bool {
    path.split('/').any(is_git_name)
}

/// Whether Windows takes `name`, one segment of a path, for a device and creates no file or
/// folder under it: a device name alone, before an extension or a stream name, or followed by
/// spaces, in any case. The names are those Microsoft's "Naming Files, Paths, and Namespaces"
/// lists, and the console names git's `is_valid_win32_path` adds.
pub(crate) fn is_windows_device(name: &str) -> bool {
    let base = name
        .split([':', '.'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_lowercase();
    let numbered = |prefix: &str| {
        base.strip_prefix(prefix).is_some_and(|number| {
            let mut digits = number.chars();
            matches!(
                (digits.next(), digits.next()),
                (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None)
            )
        })
    };
    matches!(
        base.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) || numbered("com")
        || numbered("lpt")
}

/// Whether any segment of `path` is one Windows takes for a device.
pub(crate) fn has_windows_device(path: &str) -> bool {
    path.split('/').any(is_windows_device)
}

/// One segment as the loosest file system reads it, so two segments that fold alike are one
/// file somewhere: without the characters HFS+ ignores (APFS keeps them, so this also refuses
/// names only APFS tells apart), cut at a `:` Windows reads as a stream name, without the
/// trailing dots and spaces Windows drops, with case fully folded as APFS folds it (`ß` meets
/// `ss`), and with accented letters decomposed as macOS compares them (`é` as one character
/// meets `e` and an accent).
pub(crate) fn fold(segment: &str) -> String {
    let kept: String = segment
        .chars()
        .filter(|character| !is_ignored_by_hfs(*character))
        .collect();
    let name = kept.split(':').next().unwrap_or_default();
    // Upper then lower case meets `ſ` with `s`, `ı` with `i` and `ς` with `σ`.
    name.trim_end_matches(['.', ' '])
        .to_uppercase()
        .to_lowercase()
        .nfd()
        .collect()
}

/// The characters HFS+ leaves out when it compares names, as git lists them.
fn is_ignored_by_hfs(character: char) -> bool {
    matches!(
        character,
        '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}'
    )
}
