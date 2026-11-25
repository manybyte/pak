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

//! Starting a project: the `.pak.json` `pak init` writes, and the `.gitignore` line that keeps
//! installed packages out of version control.

#[cfg(test)]
mod tests;

use crate::manifest::{self, PackageName};
use crate::message::{Id, Message};
use crate::pack;
use crate::problems::Failure;

/// The folder packages are installed in, at the project root. Nothing in it ever ships.
pub const INSTALL_FOLDER: &str = ".paks";

/// The version a named project starts at.
pub const FIRST_VERSION: &str = "0.1.0";

/// The file `pak init` adds the install folder to.
pub const GITIGNORE: &str = ".gitignore";

/// The `.pak.json` of a new project: the standard layout in `files`, plus the name and the first
/// version when there is a name.
#[must_use]
pub fn manifest(name: Option<&PackageName>) -> String {
    // A package name and the standard paths hold no character JSON escapes, so each is quoted as is.
    let files: Vec<String> = pack::standard_layout()
        .map(|path| format!("\"{path}\""))
        .collect();
    let named = name.map_or_else(String::new, |name| {
        format!("  \"name\": \"{name}\",\n  \"version\": \"{FIRST_VERSION}\",\n")
    });
    format!(
        "{{\n  \"pak\": 1,\n{named}  \"files\": [{}]\n}}\n",
        files.join(", ")
    )
}

/// The `.gitignore` text with the install folder added at the end, or `None` when a line of it
/// already ignores the folder, as `.paks/`, `.paks`, `/.paks/` or `/.paks`.
#[must_use]
pub fn ignore_installs(gitignore: &str) -> Option<String> {
    let ignored = gitignore.lines().any(|line| {
        let line = line.trim_end();
        let line = line.strip_prefix('/').unwrap_or(line);
        line.strip_suffix('/').unwrap_or(line) == INSTALL_FOLDER
    });
    if ignored {
        return None;
    }
    let mut text = gitignore.to_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(INSTALL_FOLDER);
    text.push_str("/\n");
    Some(text)
}

/// What `pak init` writes, and the lines it prints once it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The new `.pak.json`.
    pub manifest: String,
    /// The `.gitignore` to save, or `None` when the one there already ignores the install folder.
    pub gitignore: Option<String>,
    /// A line for each file written.
    pub lines: Vec<Message>,
}

/// Starts a project named `name`, when one is given, whose `.gitignore` reads `gitignore`, empty
/// when it has none.
///
/// # Errors
///
/// Returns a name that breaks a rule, saying what a good one looks like, or that the project
/// already has a `.pak.json`.
pub fn start(name: Option<&str>, manifest_exists: bool, gitignore: &str) -> Result<Start, Failure> {
    let name = name
        .map(|text| PackageName::parse(text).map_err(|error| Failure::new(error.explain(text))))
        .transpose()?;
    if manifest_exists {
        return Err(already_exists());
    }
    let ignored = ignore_installs(gitignore);
    let mut lines = vec![Message::new(Id::Wrote).with("file", manifest::FILE_NAME)];
    if ignored.is_some() {
        lines.push(
            Message::new(Id::AddedLine)
                .with("line", format!("{INSTALL_FOLDER}/"))
                .with("file", GITIGNORE),
        );
    }
    Ok(Start {
        manifest: self::manifest(name.as_ref()),
        gitignore: ignored,
        lines,
    })
}

/// What `pak install` starts in a folder with no `.pak.json`, whose `.gitignore` reads
/// `gitignore`: with `packages` named, the project `pak init` with no name starts, so they have a
/// project to join.
///
/// # Errors
///
/// Returns that there is no `.pak.json` when `packages` is empty: there is nothing to install.
pub fn for_install<T>(packages: &[T], gitignore: &str) -> Result<Start, Failure> {
    if packages.is_empty() {
        return Err(manifest::not_found());
    }
    start(None, false, gitignore)
}

/// The project already has a `.pak.json`, which `pak init` never replaces.
#[must_use]
pub fn already_exists() -> Failure {
    Failure::new(Message::new(Id::AlreadyExists).with("file", manifest::FILE_NAME))
}
