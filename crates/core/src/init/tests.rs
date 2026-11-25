// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
// Co-author:      Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Shawn Bullock
// Copyright (c) 2026 Abhishek Mallepalli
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

use super::{for_install, ignore_installs};
use crate::message::ENGLISH;

#[test]
fn a_line_ignoring_the_install_folder_with_trailing_spaces_keeps_the_gitignore() {
    assert_eq!(ignore_installs("/.paks  \n"), None);
}

#[test]
fn a_line_led_by_a_space_does_not_ignore_the_install_folder() {
    assert_eq!(
        ignore_installs(" .paks/\n"),
        Some(" .paks/\n.paks/\n".to_owned())
    );
}

#[test]
fn install_naming_a_package_starts_the_project_init_starts() {
    let start = for_install(&["../libnes"], "build/\n").unwrap();
    assert_eq!(
        start.manifest,
        "{\n  \"pak\": 1,\n  \"files\": [\"include\", \"inc\", \"lib\", \"src\", \"assets\", \"docs\", \"README.md\", \"LICENSE\"]\n}\n"
    );
    assert_eq!(start.gitignore.as_deref(), Some("build/\n.paks/\n"));
    let lines: Vec<String> = start
        .lines
        .iter()
        .map(|line| line.render(&ENGLISH))
        .collect();
    assert_eq!(lines, ["wrote .pak.json", "added .paks/ to .gitignore"]);
}

#[test]
fn install_naming_no_package_has_no_project_to_start() {
    let failure = for_install::<&str>(&[], "").unwrap_err();
    let errors: Vec<String> = failure
        .errors
        .iter()
        .map(|error| error.render(&ENGLISH))
        .collect();
    assert_eq!(errors, ["there's no .pak.json"]);
    assert_eq!(
        failure
            .resolve
            .map(|resolve| resolve.render(&ENGLISH))
            .as_deref(),
        Some("pak init")
    );
}
