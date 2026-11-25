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

//! Choosing what a GitHub dependency installs from the repository's refs, which the caller
//! fetches.

use std::collections::{BTreeMap, BTreeSet};

use pak_core::manifest::Source;
use pak_core::problems::Failure;
use pak_core::tags::{self, Choice, Refs, Tag};
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::js;

/// What the GitHub dependency `source` installs, given the repository's `refs`
/// (`{ defaultBranch, tags, branches, commits }`, tags peeled to commits): `{ kind: "versions",
/// tags }` for the resolver, `{ kind: "defaultBranch", branch, commit }` for a repository with no
/// version tags, or `{ kind: "rev", reference, commit }` for a `#` pin.
///
/// # Errors
///
/// Throws a source that isn't a GitHub dependency, or a revision no ref resolves or more than one
/// commit matches.
#[wasm_bindgen(js_name = chooseTag)]
pub fn choose_tag(source: &str, refs: &JsValue) -> Result<JsValue, JsValue> {
    let Source::Github { repo, pin } = js::github_source(source)? else {
        return Err(js::shape("a `github:` source"));
    };
    let refs = refs_from_js(refs)?;
    let choice = tags::choose(&repo, &refs, pin.as_ref()).map_err(|error| {
        js::failure(&Failure {
            errors: error.messages(),
            resolve: None,
        })
    })?;
    Ok(js::to_js(&match choice {
        Choice::Versions(tags) => json!({
            "kind": "versions",
            "tags": tags.iter().map(tag_view).collect::<Vec<_>>(),
        }),
        Choice::DefaultBranch { branch, commit } => json!({
            "kind": "defaultBranch",
            "branch": branch,
            "commit": commit,
        }),
        Choice::Rev { reference, commit } => json!({
            "kind": "rev",
            "reference": reference,
            "commit": commit,
        }),
    }))
}

/// Checks the version tag `tag` against the `version` its commit's `.pak.json` gives `package`.
///
/// # Errors
///
/// Throws when the tag names another version.
#[wasm_bindgen(js_name = checkTag)]
pub fn check_tag(package: &str, tag: &str, version: &str) -> Result<(), JsValue> {
    let package = js::package_name(package)?;
    let version = js::version(version)?;
    tags::check_tag(&package, tag, &version).map_err(|error| {
        js::failure(&Failure {
            errors: error.messages(),
            resolve: None,
        })
    })
}

/// A tag as plain values: `{ name, version, commit }`.
pub(crate) fn tag_view(tag: &Tag) -> Value {
    json!({
        "name": tag.name,
        "version": tag.version.to_string(),
        "commit": tag.commit,
    })
}

/// Each `{ name, version, commit }` of `tags`, as [`tag_view`] gives them.
pub(crate) fn tags_from_js(tags: &JsValue) -> Result<Vec<Tag>, JsValue> {
    js::array(tags, "an array of { name, version, commit }")?
        .iter()
        .map(|tag| {
            Ok(Tag {
                name: js::string(&tag, "name")?,
                version: js::version(&js::string(&tag, "version")?)?,
                commit: js::string(&tag, "commit")?,
            })
        })
        .collect()
}

fn refs_from_js(refs: &JsValue) -> Result<Refs, JsValue> {
    let value = js::from_js(refs)?;
    let names = |key: &str| -> Result<BTreeMap<String, String>, JsValue> {
        match &value[key] {
            Value::Null => Ok(BTreeMap::new()),
            Value::Object(map) => map
                .iter()
                .map(|(name, commit)| {
                    commit
                        .as_str()
                        .map(|commit| (name.clone(), commit.to_owned()))
                        .ok_or_else(|| js::shape(&format!("`{key}` mapping names to commits")))
                })
                .collect(),
            _ => Err(js::shape(&format!("`{key}` mapping names to commits"))),
        }
    };
    let commits = match &value["commits"] {
        Value::Null => BTreeSet::new(),
        Value::Array(commits) => commits
            .iter()
            .map(|commit| {
                commit
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| js::shape("`commits` as an array of strings"))
            })
            .collect::<Result<_, _>>()?,
        _ => return Err(js::shape("`commits` as an array of strings")),
    };
    Ok(Refs {
        default_branch: value["defaultBranch"]
            .as_str()
            .ok_or_else(|| js::shape("`defaultBranch` as a string"))?
            .to_owned(),
        tags: names("tags")?,
        branches: names("branches")?,
        commits,
    })
}
