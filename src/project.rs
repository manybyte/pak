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

//! A project on disk: its `.pak.json`, read with its exact text and saved whole, and the files
//! its packing list reaches, which `pak it` packs and a path dependency copies.

use std::fs;
use std::io;
use std::path::Path;

use pak_core::install::Unpacked;
use pak_core::manifest::{self, Manifest, Parsed};
use pak_core::message::{Id, Message, io_reason};
use pak_core::pack::{self, EntryKind, Packed, PackingList, ProjectEntry};

use crate::output::{self, Failure};
use crate::save;

/// Each entry under the project at `root` that `manifest`'s packing list can reach, never
/// following a link; `output` names files the command writes at the root, never listed.
pub fn list(
    root: &Path,
    manifest: &Manifest,
    output: &[String],
) -> Result<Vec<ProjectEntry>, Failure> {
    let mut project = Vec::new();
    list_project(root, "", &PackingList::new(manifest), output, &mut project)?;
    Ok(project)
}

/// The files `selection` takes from the project at `root`, each read; its `.pak.json` is
/// `text`, the text that was checked.
pub fn read(root: &Path, text: &str, selection: &[Packed]) -> Result<Vec<Unpacked>, Failure> {
    selection
        .iter()
        .map(|packed| {
            let bytes = if packed.source.as_str() == manifest::FILE_NAME {
                text.as_bytes().to_vec()
            } else {
                fs::read(root.join(packed.source.as_str()))
                    .map_err(|error| cant_read(packed.source.as_str(), &error))?
            };
            Ok(Unpacked {
                path: packed.archive_path.clone(),
                bytes,
            })
        })
        .collect()
}

/// Lists what the packing list can reach under `folder`, never following a link; `output` names
/// the files the command writes at the project root, which are never listed.
fn list_project(
    root: &Path,
    folder: &str,
    packing_list: &PackingList,
    output: &[String],
    project: &mut Vec<ProjectEntry>,
) -> Result<(), Failure> {
    let unreadable = |error: io::Error| {
        if folder.is_empty() {
            cant_read(Message::new(Id::ThisFolder), &error)
        } else {
            cant_read(folder, &error)
        }
    };
    for entry in fs::read_dir(root.join(folder)).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name();
        let shown_name = name.to_string_lossy();
        let path = if folder.is_empty() {
            shown_name.clone().into_owned()
        } else {
            format!("{folder}/{shown_name}")
        };
        if !packing_list.wants(&path) || (folder.is_empty() && output.contains(&path)) {
            continue;
        }
        if name.to_str().is_none() {
            return Err(Failure::new(Message::new(Id::BadName).with("path", path))
                .resolve(Message::new(Id::RenameIt)));
        }
        let kind = entry.file_type().map_err(unreadable)?;
        if kind.is_dir() {
            list_project(root, &path, packing_list, output, project)?;
            continue;
        }
        project.push(pack::entry(
            &path,
            if kind.is_symlink() {
                EntryKind::Link
            } else if kind.is_file() {
                EntryKind::File
            } else {
                EntryKind::Special
            },
        )?);
    }
    Ok(())
}

/// Reads and parses the project's `.pak.json`, keeping its exact text.
pub fn load(root: &Path) -> Result<(String, Parsed), Failure> {
    let (text, parsed) = load_quietly(root)?;
    for warning in manifest::warnings(&parsed.warnings, manifest::FILE_NAME) {
        output::warning(&warning);
    }
    Ok((text, parsed))
}

/// [`load`] without its warnings, for a second read of a file already warned about.
pub fn load_quietly(root: &Path) -> Result<(String, Parsed), Failure> {
    let text = fs::read_to_string(root.join(manifest::FILE_NAME)).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            manifest::not_found().into()
        } else {
            cant_read(manifest::FILE_NAME, &error)
        }
    })?;
    let parsed = manifest::parse(&text)?;
    Ok((text, parsed))
}

/// Saves `text` as the project's `.pak.json`, whole.
pub fn save(root: &Path, text: &str) -> Result<(), Failure> {
    save::reported(
        manifest::FILE_NAME,
        save::whole(&root.join(manifest::FILE_NAME), text.as_bytes()),
    )
}

fn cant_read(file: impl Into<pak_core::message::Value>, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", file)
            .with("reason", io_reason(error.kind())),
    )
}

impl From<manifest::Error> for Failure {
    fn from(error: manifest::Error) -> Self {
        manifest_failure(&error, manifest::FILE_NAME)
    }
}

/// The problems in the manifest `file`, each said to be in it; a manifest from a newer pak says to
/// update pak.
pub fn manifest_failure(error: &manifest::Error, file: &str) -> Failure {
    manifest::failure(error, file).into()
}
