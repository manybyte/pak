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

//! Values crossing the JavaScript boundary: JSON-shaped values both ways, the files a `.pak`
//! holds, and failures as JavaScript errors in pak's own words.

use js_sys::{Array, JSON, Object, Reflect, Uint8Array};
use pak_core::install::Unpacked;
use pak_core::manifest::{self, DependencyPath, GithubRepo, PackageName, Source};
use pak_core::message::{ENGLISH, Message};
use pak_core::pack::ArchivePath;
use pak_core::problems::Failure;
use wasm_bindgen::{JsCast as _, JsValue};

/// `value` as a plain JavaScript value.
///
/// # Panics
///
/// Never: `JSON.parse` reads every text `serde_json` writes.
pub(crate) fn to_js(value: &serde_json::Value) -> JsValue {
    JSON::parse(&value.to_string()).expect("JSON.parse reads what serde_json writes")
}

/// A JavaScript value read as JSON; `undefined` reads as `null`.
pub(crate) fn from_js(value: &JsValue) -> Result<serde_json::Value, JsValue> {
    if value.is_undefined() {
        return Ok(serde_json::Value::Null);
    }
    let text = JSON::stringify(value)?
        .as_string()
        .ok_or_else(|| shape("a JSON value"))?;
    serde_json::from_str(&text).map_err(|_| shape("a JSON value"))
}

/// The error for a value the caller passed in the wrong shape: a bug in the caller, never
/// something a person fixes.
pub(crate) fn shape(expected: &str) -> JsValue {
    js_sys::TypeError::new(&format!("expected {expected}")).into()
}

/// `message` as a person reads it.
pub(crate) fn text(message: &Message) -> String {
    message.render(&ENGLISH)
}

/// Each of `messages` as a person reads it.
pub(crate) fn texts(messages: &[Message]) -> Vec<String> {
    messages.iter().map(text).collect()
}

/// `failure` as a JavaScript `Error`: its message holds the lines the command line prints after
/// `error:`, one per line; `errors` lists them, `resolve` is the next step, when pak knows one,
/// and `lines` is everything the command line prints for it, `error:` and `resolve:` lines.
pub(crate) fn failure(failure: &Failure) -> JsValue {
    let errors = texts(&failure.errors);
    let error = js_sys::Error::new(&errors.join("\n"));
    let list: Array = errors.iter().map(|line| JsValue::from_str(line)).collect();
    set(&error, "errors", &list);
    let lines: Array = failure
        .lines(&ENGLISH)
        .iter()
        .map(|line| JsValue::from_str(line))
        .collect();
    set(&error, "lines", &lines);
    let resolve = failure
        .resolve
        .as_ref()
        .map_or(JsValue::UNDEFINED, |step| JsValue::from_str(&text(step)));
    set(&error, "resolve", &resolve);
    error.into()
}

/// One problem, with no next step, as a JavaScript `Error`.
pub(crate) fn problem(message: Message) -> JsValue {
    failure(&Failure {
        errors: vec![message],
        resolve: None,
    })
}

/// The failure for a manifest's problems, each said to be in `.pak.json`.
pub(crate) fn manifest_failure(error: &manifest::Error) -> JsValue {
    failure(&manifest::failure(error, manifest::FILE_NAME))
}

pub(crate) fn set(target: &JsValue, key: &str, value: &JsValue) {
    let _ = Reflect::set(target, &JsValue::from_str(key), value);
}

fn get(source: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    Reflect::get(source, &JsValue::from_str(key))
}

/// The text at `key` of `source`.
pub(crate) fn string(source: &JsValue, key: &str) -> Result<String, JsValue> {
    get(source, key)?
        .as_string()
        .ok_or_else(|| shape(&format!("`{key}` as a string")))
}

/// Whether `key` of `source` is `true`; absent reads as `false`.
pub(crate) fn flag(source: &JsValue, key: &str) -> Result<bool, JsValue> {
    Ok(get(source, key)?.as_bool().unwrap_or(false))
}

/// `value` as a JavaScript array.
pub(crate) fn array(value: &JsValue, expected: &str) -> Result<Array, JsValue> {
    value
        .dyn_ref::<Array>()
        .cloned()
        .ok_or_else(|| shape(expected))
}

/// Each `{ path, bytes }` of `files` as a file of a package.
pub(crate) fn files_from_js(files: &JsValue) -> Result<Vec<Unpacked>, JsValue> {
    array(files, "an array of { path, bytes }")?
        .iter()
        .map(|file| {
            let path = archive_path(&string(&file, "path")?)?;
            let bytes: Uint8Array = get(&file, "bytes")?
                .dyn_into()
                .map_err(|_| shape("`bytes` as a Uint8Array"))?;
            Ok(Unpacked {
                path,
                bytes: bytes.to_vec(),
            })
        })
        .collect()
}

/// `files` as a JavaScript array of `{ path, bytes }`.
pub(crate) fn files_to_js(files: &[Unpacked]) -> Array {
    files
        .iter()
        .map(|file| {
            let object = Object::new();
            set(&object, "path", &JsValue::from_str(file.path.as_str()));
            set(&object, "bytes", &Uint8Array::from(file.bytes.as_slice()));
            JsValue::from(object)
        })
        .collect()
}

/// `text` as a plain path inside a package.
pub(crate) fn archive_path(text: &str) -> Result<ArchivePath, JsValue> {
    ArchivePath::parse(text).map_err(|error| problem(error.explain(text)))
}

/// `text` as a dependency's path.
pub(crate) fn dependency_path(text: &str) -> Result<DependencyPath, JsValue> {
    DependencyPath::parse(text).map_err(|error| problem(error.explain(text)))
}

/// `text` as a package name, `@owner/name`.
pub(crate) fn package_name(text: &str) -> Result<PackageName, JsValue> {
    PackageName::parse(text).map_err(|error| problem(error.explain(text)))
}

/// `text` as a release version.
pub(crate) fn version(text: &str) -> Result<semver::Version, JsValue> {
    semver::Version::parse(text).map_err(|_| shape(&format!("a version, not {text:?}")))
}

/// The source `text` names, written as `.pak.json` writes a GitHub dependency:
/// `github:owner/repo`, with an optional `@requirement` or `#rev`.
pub(crate) fn github_source(text: &str) -> Result<Source, JsValue> {
    manifest::github_argument(text).map_err(|error| manifest_failure(&error))
}

/// The repository `text` names, `owner/repo`.
pub(crate) fn github_repo(text: &str) -> Result<GithubRepo, JsValue> {
    match github_source(&format!("github:{text}"))? {
        Source::Github { repo, .. } => Ok(repo),
        _ => Err(shape("a repository, `owner/repo`")),
    }
}
