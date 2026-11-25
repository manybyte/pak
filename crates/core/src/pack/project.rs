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

//! `pak it` on a project: whether the manifest lets it pack, which listed entries it reads, the
//! archive's name, and the line that reports it.

use crate::install::Package;
use crate::manifest::{self, DependencyPath, Manifest, PackageName, Source};
use crate::message::{Id, Message, ToMessage};
use crate::problems::Failure;

use super::{
    ArchivePath, EntryKind, Packed, ProjectEntry, check, choose, choose_allowing_names, failure,
    file_name, local_files, release_instead,
};

/// The name of the partial file a save of `file_name` writes first, in the same folder.
#[must_use]
pub fn partial_name(file_name: &str) -> String {
    format!(".{file_name}.partial")
}

/// The files `pak it` writes at the project root while packing `name`, never packed themselves.
#[must_use]
pub fn written_files(name: &PackageName) -> [String; 2] {
    let archive = file_name(name);
    let partial = partial_name(&archive);
    [archive, partial]
}

/// The package's name, once `manifest` alone shows nothing that stops packing the project in the
/// folder `folder`. A dependency on a `.pak` file stops it unless `allow_local`; when `read` finds
/// that package, the failure names the release to depend on instead.
///
/// # Errors
///
/// Returns a manifest with no name or version, saying what to add, a pattern that doesn't parse,
/// or each dependency on a `.pak` file.
pub fn packable<'m>(
    manifest: &'m Manifest,
    folder: &str,
    allow_local: bool,
    read: impl FnOnce(&DependencyPath) -> Option<Package>,
) -> Result<&'m PackageName, Failure> {
    let (Some(name), Some(_)) = (&manifest.name, &manifest.version) else {
        let like = manifest
            .name
            .as_ref()
            .map_or_else(|| PackageName::like(folder), ToString::to_string);
        return Err(Failure::new(
            Message::new(Id::NeedsNameVersion).with("file", manifest::FILE_NAME),
        )
        .resolve(
            Message::new(Id::AddNameVersion)
                .with("name", like)
                .with("file", manifest::FILE_NAME),
        ));
    };
    check(manifest).map_err(|error| failure(&error))?;
    if !allow_local {
        local_files(manifest).map_err(|error| {
            let stopped = failure(&error);
            match release(manifest, read) {
                Some(release) => {
                    stopped.resolve(Message::new(Id::DependOnRelease).with("release", release))
                }
                None => stopped,
            }
        })?;
    }
    Ok(name)
}

/// The `.pak` file whose package [`packable`] reads to name a release when a dependency on a
/// `.pak` file stops packing: the project's first such dependency.
#[must_use]
pub fn release_file(manifest: &Manifest) -> Option<&DependencyPath> {
    manifest
        .dependencies
        .iter()
        .find_map(|dependency| match &dependency.source {
            Source::File { path } => Some(path),
            _ => None,
        })
}

/// The release to name in place of the project's first dependency on a `.pak` file, when `read`
/// finds the package in that file.
fn release(
    manifest: &Manifest,
    read: impl FnOnce(&DependencyPath) -> Option<Package>,
) -> Option<String> {
    let package = read(release_file(manifest)?)?;
    Some(release_instead(&package.name, package.version.release()?))
}

/// One entry of a project listing at `path`, relative to the project root.
///
/// # Errors
///
/// Returns a path no package can hold, with renaming it as the next step.
pub fn entry(path: &str, kind: EntryKind) -> Result<ProjectEntry, Failure> {
    let checked = ArchivePath::parse(path)
        .map_err(|error| Failure::new(error.explain(path)).resolve(Message::new(Id::RenameIt)))?;
    Ok(ProjectEntry {
        path: checked,
        kind,
    })
}

/// The files `pak it` packs as `name` from `manifest` and `project`, the entries the packing list
/// reaches, leaving out the files it writes itself; with `allow_names`, a warning for each name
/// that clashes on macOS or Windows, or that Windows keeps for devices.
///
/// # Errors
///
/// Returns every problem packing finds.
pub fn choose_project(
    manifest: &Manifest,
    name: &PackageName,
    project: &[ProjectEntry],
    allow_names: bool,
) -> Result<(Vec<Packed>, Vec<Message>), Failure> {
    let written = written_files(name);
    let listed: Vec<ProjectEntry> = project
        .iter()
        .filter(|entry| !written.iter().any(|file| file == entry.path.as_str()))
        .cloned()
        .collect();
    if allow_names {
        choose_allowing_names(manifest, &listed).map(|(selection, names)| {
            (selection, names.iter().map(ToMessage::to_message).collect())
        })
    } else {
        choose(manifest, &listed).map(|selection| (selection, Vec::new()))
    }
    .map_err(|error| failure(&error))
}

/// The line `pak it` prints once it has written `file_name` from `manifest`: `count` files in
/// `size` bytes.
#[must_use]
pub fn packed(file_name: &str, manifest: &Manifest, count: usize, size: usize) -> Message {
    let shown = |field: Option<String>| field.unwrap_or_default();
    Message::new(Id::Packed)
        .with("file", file_name)
        .with(
            "package",
            shown(manifest.name.as_ref().map(ToString::to_string)),
        )
        .with(
            "version",
            shown(manifest.version.as_ref().map(ToString::to_string)),
        )
        .with("count", count)
        .with("size", size)
}

/// The archive `file_name` couldn't be built: packing checked every path first, so this is
/// pak's own fault.
#[must_use]
pub fn cant_build(file_name: &str) -> Failure {
    Failure::new(
        Message::new(Id::CantSave)
            .with("file", file_name)
            .with("reason", Message::new(Id::CantBuild)),
    )
}
