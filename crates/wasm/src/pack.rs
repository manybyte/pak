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

//! Packing: which project files a `.pak` holds and where each lands, and writing the archive from
//! the bytes the caller reads.

use pak_core::manifest::{self, Manifest};
use pak_core::message::{Id, Message, ToMessage as _};
use pak_core::pack::{self, EntryKind, Packed};
use pak_core::problems::Failure;
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::js;

/// What the packing list of a `.pak.json` can reach, for a caller deciding which parts of the
/// project to list.
#[wasm_bindgen]
pub struct PackingList(pack::PackingList);

#[wasm_bindgen]
impl PackingList {
    /// The packing list `manifest`, the `.pak.json` text, sets out.
    ///
    /// # Errors
    ///
    /// Throws every problem with the manifest.
    #[wasm_bindgen(constructor)]
    pub fn new(manifest: &str) -> Result<PackingList, JsValue> {
        Ok(Self(pack::PackingList::new(&parse(manifest)?)))
    }

    /// Whether the caller should list `path`: it is, holds, or sits inside something the list
    /// names, and isn't somewhere that never ships.
    #[must_use]
    pub fn wants(&self, path: &str) -> bool {
        self.0.wants(path)
    }
}

/// The files a `.pak` holds, from `manifest`, the `.pak.json` text, and `entries`, the project
/// listed as `{ path, kind }` with kind `file`, `link` or `special`: `{ files, warnings }`, each
/// file `{ source, archivePath }` in archive order. With `allow_names`, names that clash on macOS
/// or Windows, or that Windows keeps for devices, pack with a warning each.
///
/// # Errors
///
/// Throws every problem with the manifest, or every problem packing finds, as the command line
/// reports them.
#[wasm_bindgen(js_name = choosePackFiles)]
pub fn choose_pack_files(
    manifest: &str,
    entries: &JsValue,
    allow_names: bool,
) -> Result<JsValue, JsValue> {
    let manifest = parse(manifest)?;
    let project = listing(entries)?
        .into_iter()
        .map(|(path, kind)| pack::entry(&path, kind))
        .collect::<Result<Vec<_>, Failure>>()
        .map_err(|failure| js::failure(&failure))?;
    let (selection, names) = if allow_names {
        pack::choose_allowing_names(&manifest, &project)
    } else {
        pack::choose(&manifest, &project).map(|selection| (selection, Vec::new()))
    }
    .map_err(|error| js::failure(&pack::failure(&error)))?;
    Ok(js::to_js(&json!({
        "files": packed_files(&selection),
        "warnings": names
            .iter()
            .map(|name| js::text(&name.to_message()))
            .collect::<Vec<_>>(),
    })))
}

/// Checks that `manifest`, the `.pak.json` text, depends on no `.pak` file, which nobody
/// installing the package has.
///
/// # Errors
///
/// Throws every problem with the manifest, or each dependency on a `.pak` file.
#[wasm_bindgen(js_name = checkLocalFiles)]
pub fn check_local_files(manifest: &str) -> Result<(), JsValue> {
    pack::local_files(&parse(manifest)?).map_err(|error| js::failure(&pack::failure(&error)))
}

/// The release to depend on in place of a `.pak` file holding `name` at `version`.
///
/// # Errors
///
/// Throws a name or version that breaks a rule.
#[wasm_bindgen(js_name = releaseInstead)]
pub fn release_instead(name: &str, version: &str) -> Result<String, JsValue> {
    Ok(pack::release_instead(
        &js::package_name(name)?,
        &js::version(version)?,
    ))
}

/// The name the archive of the package `name` gets, `<name>.pak`.
///
/// # Errors
///
/// Throws a name that breaks a rule.
#[wasm_bindgen(js_name = pakFileName)]
pub fn pak_file_name(name: &str) -> Result<String, JsValue> {
    Ok(pack::file_name(&js::package_name(name)?))
}

/// Writes the `.pak` for `files`, `{ path, bytes }` in any order: `{ bytes, cksum }`, the zip and
/// the package checksum `pak.lock` records.
///
/// # Errors
///
/// Throws a path that breaks a rule, or that the archive can't be built.
#[wasm_bindgen(js_name = writePak)]
pub fn write_pak(files: &JsValue) -> Result<JsValue, JsValue> {
    let files = js::files_from_js(files)?;
    let listed: Vec<_> = files
        .iter()
        .map(|file| (&file.path, file.bytes.as_slice()))
        .collect();
    let archive = pack::write(&listed).map_err(|_| {
        js::failure(&Failure {
            errors: vec![Message::new(Id::CantBuild)],
            resolve: None,
        })
    })?;
    let written = js_sys::Object::new();
    js_sys::Reflect::set(
        &written,
        &"bytes".into(),
        &js_sys::Uint8Array::from(archive.bytes.as_slice()),
    )?;
    js_sys::Reflect::set(&written, &"cksum".into(), &archive.cksum.as_str().into())?;
    Ok(written.into())
}

/// The package checksum of `files`, `{ path, bytes }` in any order: the one `pak.lock` records
/// for a project, a `.pak` or an install folder holding them.
///
/// # Errors
///
/// Throws a path that breaks a rule.
#[wasm_bindgen]
pub fn cksum(files: &JsValue) -> Result<String, JsValue> {
    let files = js::files_from_js(files)?;
    let listed: Vec<_> = files
        .iter()
        .map(|file| (&file.path, file.bytes.as_slice()))
        .collect();
    Ok(pack::cksum(&listed).to_string())
}

/// Each `{ path, kind }` of `entries`, a project listing, with kind `file`, `link` or `special`.
pub(crate) fn listing(entries: &JsValue) -> Result<Vec<(String, EntryKind)>, JsValue> {
    js::array(entries, "an array of { path, kind }")?
        .iter()
        .map(|entry| {
            let kind = match js::string(&entry, "kind")?.as_str() {
                "file" => EntryKind::File,
                "link" => EntryKind::Link,
                "special" => EntryKind::Special,
                _ => return Err(js::shape("an entry of kind file, link or special")),
            };
            Ok((js::string(&entry, "path")?, kind))
        })
        .collect()
}

/// Each packed file as `{ source, archivePath }`, in archive order.
pub(crate) fn packed_files(selection: &[Packed]) -> Value {
    Value::Array(
        selection
            .iter()
            .map(|packed| {
                json!({
                    "source": packed.source.as_str(),
                    "archivePath": packed.archive_path.as_str(),
                })
            })
            .collect(),
    )
}

fn parse(manifest: &str) -> Result<Manifest, JsValue> {
    manifest::parse(manifest)
        .map(|parsed| parsed.manifest)
        .map_err(|error| js::manifest_failure(&error))
}
