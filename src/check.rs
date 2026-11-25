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

//! `pak check`: reports what the installed build's links and file choices cannot settle.

use std::fs;
use std::io;
use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::message::{Id, Message, io_reason};
use pak_core::paks::{self, Installed};

use crate::output::{self, Failure};
use crate::{installed, lockfile, path, project};

/// Reports duplicate links as errors and include conflicts or unmatched choices as warnings.
pub fn run(root: &Path) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let project = parsed.manifest;
    let lock = lockfile::read(root)?;
    let paks = root.join(INSTALL_FOLDER);
    let mut used = installed::selected(root, &project, lock.as_ref())?;
    used.sort_by_key(|used| path::position(&project, lock.as_ref(), &used.name));
    let packages = used
        .iter()
        .map(|used| installed::build(root, used, &project))
        .collect::<Result<Vec<_>, _>>()?;
    let linked: Vec<_> = used
        .iter()
        .zip(&packages)
        .map(|(used, (manifest, build))| Installed {
            name: &used.name,
            version: &used.version,
            manifest,
            build,
        })
        .collect();
    let errors = paks::linked_twice(&reached(root, &paks, &linked)?, lock.as_ref());
    if !errors.is_empty() {
        return Err(Failure::many(errors).resolve(Message::new(Id::ListOneInUse)));
    }
    for warning in paks::warnings(&linked, &project) {
        output::warning(&warning);
    }
    Ok(())
}

/// Every path the owner links and the later header roots reach, relative to `.paks`.
fn reached(root: &Path, paks: &Path, linked: &[Installed<'_>]) -> Result<Vec<String>, Failure> {
    let canonical = match fs::canonicalize(paks) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(cant_read(paks, paks, &error)),
    };
    let mut paths = Vec::new();
    for (_, path) in installed::links(root)? {
        follow(&path, paks, &canonical, &mut paths)?;
    }
    for package in linked {
        for (root, _) in package.header_roots().skip(1) {
            follow(&paks.join(root), paks, &canonical, &mut paths)?;
        }
    }
    Ok(paths)
}

fn follow(
    path: &Path,
    paks: &Path,
    canonical: &Path,
    paths: &mut Vec<String>,
) -> Result<(), Failure> {
    let target = fs::canonicalize(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            // A link to nothing: a hand edit or a half-removed package.
            Failure::new(Message::new(Id::Damaged).with("file", shown(path, paks)))
                .resolve(Message::new(Id::RunInstall))
        } else {
            cant_read(path, paks, &error)
        }
    })?;
    if let Ok(relative) = target.strip_prefix(canonical) {
        paths.push(relative.to_string_lossy().replace('\\', "/"));
    }
    Ok(())
}

/// `path` as the person knows it, from the project folder.
fn shown(path: &Path, paks: &Path) -> String {
    let root = paks.parent().unwrap_or(paks);
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn cant_read(path: &Path, paks: &Path, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", shown(path, paks))
            .with("reason", io_reason(error.kind())),
    )
    .resolve(Message::new(Id::RunInstall))
}
