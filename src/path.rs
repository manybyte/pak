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

//! `pak path`: where the build finds the packages selected by the manifest and lockfile.

use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::lock::Lock;
use pak_core::manifest::{Manifest, PackageName};
use pak_core::message::{Id, Message, ToMessage};
use pak_core::paks::{self, Installed};

use crate::output::{self, Failure};
use crate::{installed, lockfile, project};

/// Prints installed files by kind, or one package's folder when no kind is given.
pub fn run(root: &Path, package: Option<&str>, kind: Option<&str>) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let project = parsed.manifest;
    let lock = lockfile::read(root)?;
    let mut used = installed::selected(root, &project, lock.as_ref())?;
    if let Some(package) = package {
        used.retain(|used| {
            used.name.to_string() == package
                || lock.as_ref().is_some_and(|lock| {
                    lock.aliases().iter().any(|(alias, id)| {
                        alias.as_str() == package
                            && id.name == used.name
                            && id.version == used.version
                    })
                })
        });
        if used.is_empty() {
            return Err(Failure::new(
                Message::new(Id::NotInstalled).with("package", package),
            ));
        }
    }

    let mut packages = Vec::with_capacity(used.len());
    for used in &used {
        let folder = paks::folder(&used.name, &used.version);
        let shown = format!("{INSTALL_FOLDER}/{folder}");
        if kind.is_none() {
            installed::files(root, used)?;
            output::value(&shown);
            return Ok(());
        }
        let (manifest, build) = installed::build(root, used, &project)?;
        let position = position(&project, lock.as_ref(), &used.name);
        packages.push((position, used, manifest, build));
    }
    packages.sort_by_key(|(position, ..)| *position);

    let linked: Vec<Installed<'_>> = packages
        .iter()
        .map(|(_, used, manifest, build)| Installed {
            name: &used.name,
            version: &used.version,
            manifest,
            build,
        })
        .collect();
    let paths = match (package, kind) {
        (Some(_), Some(kind)) => linked[0].paths(kind, &project.glossary),
        (None, Some(kind)) => paks::paths(kind, &project.glossary, &linked)
            .map_err(|error| Failure::new(error.to_message()))?,
        (_, None) => Vec::new(),
    };
    for path in &paths {
        output::value(path);
    }
    Ok(())
}

/// Where the package `name` comes in the project's dependencies: the place of the key `pak.lock`
/// resolves to it, by alias or by the package's own name; after them all when none does.
pub(crate) fn position(project: &Manifest, lock: Option<&Lock>, name: &PackageName) -> usize {
    project
        .dependencies
        .iter()
        .position(|dependency| {
            dependency.key == name.to_string()
                || lock.is_some_and(|lock| {
                    lock.aliases()
                        .iter()
                        .any(|(alias, id)| alias.as_str() == dependency.key && id.name == *name)
                })
        })
        .unwrap_or(usize::MAX)
}
