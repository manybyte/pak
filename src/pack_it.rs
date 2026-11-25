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

//! `pak it`: runs `prepack` once approved, lists the project, packs what `pak_core` chooses
//! into `<name>.pak` and reports it.

use std::path::Path;

use pak_core::manifest::{Manifest, PackageName, Parsed};
use pak_core::message::ToMessage;
use pak_core::pack::{self, ArchivePath, Packed};

use crate::install;
use crate::output::{self, Failure};
use crate::project::{self, load};
use crate::save;
use crate::script;

pub use pak_core::command::PackOptions as Options;

/// Packs the project at `root`.
pub fn run(root: &Path, options: Options) -> Result<(), Failure> {
    let (mut text, mut parsed) = load(root)?;
    if let Some(script) = parsed.manifest.scripts.prepack.clone() {
        packable(root, &parsed.manifest, options)?;
        script::run(root, "prepack", &script, options.allow_scripts)?;
        // `prepack` may rewrite `.pak.json`; the text read now is the one checked and packed.
        (text, parsed) = project::load_quietly(root)?;
    }
    let Parsed { manifest, .. } = parsed;
    let name = packable(root, &manifest, options)?;
    let file_name = pack::file_name(name);

    let output = pack::written_files(name);
    let project = project::list(root, &manifest, &output)?;
    let selection = if options.allow_fsnames {
        let (selection, names) = pack::choose_allowing_names(&manifest, &project)?;
        for name in &names {
            output::warning(&name.to_message());
        }
        selection
    } else {
        pack::choose(&manifest, &project)?
    };

    let contents = project::read(root, &text, &selection)?;
    let files: Vec<(&ArchivePath, &[u8])> = contents
        .iter()
        .map(|file| (&file.path, file.bytes.as_slice()))
        .collect();
    let archive = pack::write(&files).map_err(|_| Failure::from(pack::cant_build(&file_name)))?;
    save::reported(
        &file_name,
        save::whole(&root.join(&file_name), &archive.bytes),
    )?;

    report(&file_name, &manifest, &selection, &archive, options.list);
    Ok(())
}

/// The name, once the manifest alone shows nothing that stops packing. A dependency on a `.pak`
/// file at `root` that stops it names the release to depend on instead, when the file is there
/// to read.
fn packable<'m>(
    root: &Path,
    manifest: &'m Manifest,
    options: Options,
) -> Result<&'m PackageName, Failure> {
    let folder = root
        .file_name()
        .map(|folder| folder.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(pack::packable(
        manifest,
        &folder,
        options.allow_local,
        |path| install::read_package(root, path).ok(),
    )?)
}

impl From<pack::Error> for Failure {
    fn from(error: pack::Error) -> Self {
        pack::failure(&error).into()
    }
}

/// The packed line and the checksum; with `list`, every packed file.
fn report(
    file_name: &str,
    manifest: &Manifest,
    selection: &[Packed],
    archive: &pack::Archive,
    list: bool,
) {
    output::done(&pack::packed(
        file_name,
        manifest,
        selection.len(),
        archive.bytes.len(),
    ));

    output::value(archive.cksum.as_str());
    if list {
        for packed in selection {
            output::value(&format!("  {}", packed.archive_path));
        }
    }
}
