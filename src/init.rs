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

//! `pak init`: starts a project with a `.pak.json` and keeps `.paks/` out of git.

use std::fs;
use std::io;
use std::path::Path;

use pak_core::init::{self, GITIGNORE, Start};
use pak_core::manifest;
use pak_core::message::{Id, Message, io_reason};

use crate::output::{self, Failure};
use crate::save::{self, SaveError};

/// Starts a project at `root`, named `name` when one is given.
pub fn run(root: &Path, name: Option<&str>) -> Result<(), Failure> {
    let exists = manifest_exists(root)?;
    let gitignore = if exists {
        String::new()
    } else {
        read_gitignore(root)?
    };
    write(root, &init::start(name, exists, &gitignore)?)
}

/// Starts the project at `root` as `pak init` with no name would, when it has no `.pak.json`, so
/// `pak install` has a project to add `packages` to.
pub fn for_install(root: &Path, packages: &[&str]) -> Result<(), Failure> {
    if manifest_exists(root)? {
        return Ok(());
    }
    write(root, &init::for_install(packages, &read_gitignore(root)?)?)
}

fn manifest_exists(root: &Path) -> Result<bool, Failure> {
    match fs::symlink_metadata(root.join(manifest::FILE_NAME)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(cant_read(manifest::FILE_NAME, &error)),
    }
}

fn read_gitignore(root: &Path) -> Result<String, Failure> {
    match fs::read_to_string(root.join(GITIGNORE)) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(cant_read(GITIGNORE, &error)),
    }
}

/// Saves what `start` writes and prints its lines.
///
/// `.gitignore` is saved first: if `.pak.json` then can't be, running again finishes the job,
/// while the other order would leave `.gitignore` unchanged behind a manifest init won't touch.
fn write(root: &Path, start: &Start) -> Result<(), Failure> {
    if let Some(text) = &start.gitignore {
        save::reported(
            GITIGNORE,
            save::whole(&root.join(GITIGNORE), text.as_bytes()),
        )?;
    }

    match save::whole_new(&root.join(manifest::FILE_NAME), start.manifest.as_bytes()) {
        Err(SaveError::Failed(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(init::already_exists().into());
        }
        saved => save::reported(manifest::FILE_NAME, saved)?,
    }

    for line in &start.lines {
        output::done(line);
    }
    Ok(())
}

fn cant_read(file: &str, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", file)
            .with("reason", io_reason(error.kind())),
    )
}
