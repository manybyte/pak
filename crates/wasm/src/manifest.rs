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

//! Reading `.pak.json` text and editing its dependencies, keeping every other field as written.

use pak_core::manifest::{
    self, Compatibility, Dependency, Entry, File, GitPin, Main, Manifest, Source,
};
use serde_json::{Map, Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::js;

/// Reads `.pak.json` text: `{ manifest, warnings }`, the fields as plain values and each
/// warning as the command line shows it.
///
/// # Errors
///
/// Throws every problem with the text, as the command line reports it.
#[wasm_bindgen(js_name = readManifest)]
pub fn read_manifest(text: &str) -> Result<JsValue, JsValue> {
    let parsed = manifest::parse(text).map_err(|error| js::manifest_failure(&error))?;
    Ok(js::to_js(&json!({
        "manifest": view(&parsed.manifest),
        "warnings": js::texts(&manifest::warnings(&parsed.warnings, manifest::FILE_NAME)),
    })))
}

/// The text with the dependency `key` on the `.pak` file at `path`.
///
/// # Errors
///
/// Throws a path that breaks a rule, or every problem with the text.
#[wasm_bindgen(js_name = withFileDependency)]
pub fn with_file_dependency(
    text: &str,
    key: &str,
    path: &str,
    profile: Option<String>,
) -> Result<String, JsValue> {
    let path = js::dependency_path(path)?;
    manifest::with_file_dependency(text, key, &path, profile.as_deref())
        .map_err(|error| js::manifest_failure(&error))
}

/// The text with the GitHub dependency `key` on `source`, such as `github:owner/repo@0.2`.
///
/// # Errors
///
/// Throws every problem with the text or the source.
#[wasm_bindgen(js_name = withGithubDependency)]
pub fn with_github_dependency(
    text: &str,
    key: &str,
    source: &str,
    profile: Option<String>,
) -> Result<String, JsValue> {
    manifest::with_github_dependency(text, key, source, profile.as_deref())
        .map_err(|error| js::manifest_failure(&error))
}

/// The text with the path dependency `key` on the package's project folder at `path`.
///
/// # Errors
///
/// Throws a path that breaks a rule, or every problem with the text.
#[wasm_bindgen(js_name = withPathDependency)]
pub fn with_path_dependency(
    text: &str,
    key: &str,
    path: &str,
    profile: Option<String>,
) -> Result<String, JsValue> {
    let path = js::dependency_path(path)?;
    manifest::with_path_dependency(text, key, &path, profile.as_deref())
        .map_err(|error| js::manifest_failure(&error))
}

/// The text without the dependency `key` and its entry in `"use"`.
///
/// # Errors
///
/// Throws every problem with the text.
#[wasm_bindgen(js_name = withoutDependency)]
pub fn without_dependency(text: &str, key: &str) -> Result<String, JsValue> {
    manifest::without_dependency(text, key).map_err(|error| js::manifest_failure(&error))
}

/// The text with each of `packages` in `allowConflicts`.
///
/// # Errors
///
/// Throws a name that breaks a rule, or every problem with the text.
#[wasm_bindgen(js_name = withAllowedConflicts)]
pub fn with_allowed_conflicts(text: &str, packages: Vec<String>) -> Result<String, JsValue> {
    let packages = packages
        .iter()
        .map(|name| js::package_name(name))
        .collect::<Result<Vec<_>, _>>()?;
    manifest::with_allowed_conflicts(text, &packages).map_err(|error| js::manifest_failure(&error))
}

/// The dependencies `value` holds, an object written as `.pak.json`'s `dependencies` is.
pub(crate) fn dependencies(value: &Value) -> Result<Vec<Dependency>, JsValue> {
    let text = json!({ "pak": 1, "dependencies": value }).to_string();
    manifest::parse(&text)
        .map(|parsed| parsed.manifest.dependencies)
        .map_err(|error| js::manifest_failure(&error))
}

/// The manifest's fields as plain values.
pub(crate) fn view(manifest: &Manifest) -> Value {
    let text = |value: Option<String>| value.map_or(Value::Null, Value::String);
    json!({
        "pak": manifest.pak,
        "name": text(manifest.name.as_ref().map(ToString::to_string)),
        "version": text(manifest.version.as_ref().map(ToString::to_string)),
        "description": manifest.description,
        "license": text(manifest.license.as_ref().map(ToString::to_string)),
        "tags": manifest.tags,
        "main": manifest.main.as_ref().map(main),
        "files": manifest.files.as_ref().map(|entries| entries.iter().map(entry).collect::<Vec<_>>()),
        "profiles": manifest
            .profiles
            .iter()
            .map(|(name, entries)| json!({
                "name": name,
                "files": entries.iter().map(entry).collect::<Vec<_>>(),
            }))
            .collect::<Vec<_>>(),
        "kinds": manifest.kinds,
        "exclude": manifest.exclude,
        "compatibility": manifest
            .compatibility
            .iter()
            .map(|choice| choice.iter().map(compatibility).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        "dependencies": manifest.dependencies.iter().map(dependency).collect::<Vec<_>>(),
        "peerDependencies": manifest.peer_dependencies.iter().map(dependency).collect::<Vec<_>>(),
        "use": manifest.uses,
        "glossary": manifest.glossary,
        "allowConflicts": manifest.allow_conflicts.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "overrides": manifest.overrides.iter().map(dependency).collect::<Vec<_>>(),
        "scripts": { "prepack": manifest.scripts.prepack },
        "authors": manifest.authors,
        "repository": manifest.repository,
        "homepage": manifest.homepage,
        "readme": manifest.readme,
    })
}

fn main(main: &Main) -> Value {
    match main {
        Main::Path(path) => Value::String(path.to_string()),
        Main::Map(paths) => Value::Object(
            paths
                .iter()
                .map(|(name, path)| (name.clone(), Value::String(path.to_string())))
                .collect::<Map<_, _>>(),
        ),
    }
}

fn entry(entry: &Entry) -> Value {
    match entry {
        Entry::File(file) => file_view(file),
        Entry::Alternatives(alternatives) => json!({
            "alternatives": alternatives
                .iter()
                .map(|alternative| {
                    let mut view = file_view(&alternative.file);
                    view["for"] = alternative
                        .target
                        .as_ref()
                        .map_or(Value::Null, |target| Value::String(target.to_string()));
                    view
                })
                .collect::<Vec<_>>(),
        }),
    }
}

fn file_view(file: &File) -> Value {
    json!({
        "path": file.path.to_string(),
        "kind": file.kind,
        "to": file.to.as_ref().map(ToString::to_string),
    })
}

fn compatibility(entry: &Compatibility) -> Value {
    json!({ "name": entry.name, "version": entry.version })
}

/// One dependency as plain values: its key, profile and source.
pub(crate) fn dependency(dependency: &Dependency) -> Value {
    json!({
        "key": dependency.key,
        "profile": dependency.profile,
        "source": source(&dependency.source),
    })
}

fn source(source: &Source) -> Value {
    match source {
        Source::Registry { name, requirement } => json!({
            "kind": "registry",
            "name": name.to_string(),
            "requirement": requirement.to_string(),
        }),
        Source::Github { repo, pin } => json!({
            "kind": "github",
            "repo": repo.to_string(),
            "requirement": match pin {
                Some(GitPin::Requirement(requirement)) => Some(requirement.to_string()),
                _ => None,
            },
            "rev": match pin {
                Some(GitPin::Rev(rev)) => Some(rev.clone()),
                _ => None,
            },
            "written": source.github_written(),
        }),
        Source::File { path } => json!({ "kind": "file", "path": path.to_string() }),
        Source::Path {
            name,
            path,
            version,
            git,
            rev,
        } => json!({
            "kind": "path",
            "name": name.to_string(),
            "path": path.to_string(),
            "version": version.as_ref().map(ToString::to_string),
            "git": git,
            "rev": rev,
        }),
    }
}
