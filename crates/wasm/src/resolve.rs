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

//! Choosing each package's version against `pak.lock`. A choice that lacks versions or a
//! release's dependencies says what it needs; the caller fetches them, adds them to [`Known`]
//! and chooses again.

use pak_core::lock::{self, Lock};
use pak_core::manifest::{self, PackageName};
use pak_core::message::ToMessage as _;
use pak_core::resolve::{self, Chosen, Need, Origin, Outcome, Release};
use serde_json::{Map, Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::{js, manifest as manifest_view, tags};

/// What the caller has fetched so far, for [`choose_versions`].
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Known(resolve::Known);

#[wasm_bindgen]
impl Known {
    /// Nothing fetched yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records every version tag of `repo`, `owner/repo`, as `chooseTag` lists them.
    ///
    /// # Errors
    ///
    /// Throws a repository or tag in the wrong shape.
    #[wasm_bindgen(js_name = addTags)]
    pub fn add_tags(&mut self, repo: &str, tags: &JsValue) -> Result<(), JsValue> {
        let repo = js::github_repo(repo)?;
        self.0.add_tags(repo, &tags::tags_from_js(tags)?);
        Ok(())
    }

    /// Records the versions `origin` has: `versions` a choice may take, and `yanked`, which a
    /// choice takes only where `pak.lock` pins one.
    ///
    /// # Errors
    ///
    /// Throws an origin or version in the wrong shape.
    #[wasm_bindgen(js_name = addVersions)]
    pub fn add_versions(
        &mut self,
        origin: &JsValue,
        versions: Vec<String>,
        yanked: Vec<String>,
    ) -> Result<(), JsValue> {
        let origin = origin_from_js(origin)?;
        let parse = |versions: Vec<String>| {
            versions
                .iter()
                .map(|version| js::version(version))
                .collect::<Result<Vec<_>, _>>()
        };
        self.0
            .add_versions(origin, parse(versions)?, parse(yanked)?);
        Ok(())
    }

    /// Supplies the manifest name requested by a `name` need.
    ///
    /// # Errors
    ///
    /// Throws an invalid origin or package name.
    #[wasm_bindgen(js_name = addName)]
    pub fn add_name(&mut self, origin: &JsValue, name: &str) -> Result<(), JsValue> {
        self.0
            .add_name(origin_from_js(origin)?, js::package_name(name)?);
        Ok(())
    }

    /// Records what `version` of `origin` holds: its package `name` and its `dependencies`,
    /// written as `.pak.json` writes them.
    ///
    /// # Errors
    ///
    /// Throws a name or dependency that breaks a rule.
    #[wasm_bindgen(js_name = addRelease)]
    pub fn add_release(
        &mut self,
        origin: &JsValue,
        version: &str,
        name: &str,
        dependencies: &JsValue,
    ) -> Result<(), JsValue> {
        let origin = origin_from_js(origin)?;
        let version = js::version(version)?;
        let release = release(name, dependencies)?;
        self.0.add_release(origin, version, release);
        Ok(())
    }

    /// Records the local package or pinned revision the dependency `key`, written in `.pak.json`
    /// as `entry`, holds at `version`, with its package `name` and `dependencies`; returns the
    /// origin it chooses under.
    ///
    /// # Errors
    ///
    /// Throws a dependency, name or version that breaks a rule.
    #[wasm_bindgen(js_name = addFixed)]
    pub fn add_fixed(
        &mut self,
        key: &str,
        entry: &JsValue,
        version: &str,
        name: &str,
        dependencies: &JsValue,
    ) -> Result<JsValue, JsValue> {
        let source = fixed_source(key, entry)?;
        let version = js::version(version)?;
        let release = release(name, dependencies)?;
        let origin = self.0.add_fixed(&source, version, release);
        Ok(js::to_js(&origin_view(&origin)))
    }

    /// Records a versioned release from its package manifest, including an ignored-overrides warning.
    ///
    /// # Errors
    ///
    /// Throws an invalid origin or package manifest.
    #[wasm_bindgen(js_name = addReleaseManifest)]
    pub fn add_release_manifest(
        &mut self,
        origin: &JsValue,
        manifest: &str,
    ) -> Result<(), JsValue> {
        let (version, release) = release_manifest(manifest)?;
        self.0
            .add_release(origin_from_js(origin)?, version, release);
        Ok(())
    }

    /// Records a local or pinned source from its package manifest.
    ///
    /// # Errors
    ///
    /// Throws an invalid dependency entry or package manifest.
    #[wasm_bindgen(js_name = addFixedManifest)]
    pub fn add_fixed_manifest(
        &mut self,
        key: &str,
        entry: &JsValue,
        manifest: &str,
    ) -> Result<JsValue, JsValue> {
        let source = fixed_source(key, entry)?;
        let (version, release) = release_manifest(manifest)?;
        let origin = self.0.add_fixed(&source, version, release);
        Ok(js::to_js(&origin_view(&origin)))
    }
}

fn fixed_source(key: &str, entry: &JsValue) -> Result<pak_core::manifest::Source, JsValue> {
    let mut written = Map::new();
    written.insert(key.to_owned(), js::from_js(entry)?);
    manifest_view::dependencies(&Value::Object(written))?
        .into_iter()
        .next()
        .map(|dependency| dependency.source)
        .ok_or_else(|| js::shape("a dependency entry"))
}

fn release_manifest(text: &str) -> Result<(semver::Version, Release), JsValue> {
    let parsed = manifest::parse(text)
        .map_err(|error| js::manifest_failure(&error))?
        .manifest;
    let name = parsed.name.ok_or_else(|| js::shape("a package name"))?;
    let version = parsed
        .version
        .ok_or_else(|| js::shape("a package version"))?;
    Ok((
        version,
        Release {
            name,
            dependencies: parsed.dependencies,
            has_overrides: !parsed.overrides.is_empty(),
        },
    ))
}

/// Chooses each package's version for the project whose `.pak.json` is `manifest`, keeping
/// what `lock`, the `pak.lock` text, pins while it still fits. Returns `{ kind: "need", needs }`
/// to fetch and choose again, or `{ kind: "chosen", packages, beside, keys, warnings,
/// allowConflicts }`. With `allow_conflicts`, conflicts on the project's own picks are accepted
/// and named in `allowConflicts`, for the caller to save once the install succeeds.
///
/// # Errors
///
/// Throws every problem with the manifest or the lock, or why no choice fits.
#[wasm_bindgen(js_name = chooseVersions)]
pub fn choose_versions(
    manifest: &str,
    lock: Option<String>,
    known: &Known,
    allow_conflicts: bool,
) -> Result<JsValue, JsValue> {
    let mut project = manifest::parse(manifest)
        .map_err(|error| js::manifest_failure(&error))?
        .manifest;
    let lock = parse_lock(lock.as_deref())?;
    let outcome = if allow_conflicts {
        resolve::choose_allowing_conflicts(&mut project, lock.as_ref(), &known.0)
    } else {
        resolve::choose(&project, lock.as_ref(), &known.0)
    }
    .map_err(|error| js::failure(&resolve::failure(&error)))?;
    Ok(js::to_js(&match outcome {
        Outcome::Need(needs) => json!({
            "kind": "need",
            "needs": needs.iter().map(need_view).collect::<Vec<_>>(),
        }),
        Outcome::Chosen(choice) => json!({
            "kind": "chosen",
            "packages": choice
                .packages
                .iter()
                .map(|(origin, chosen)| chosen_view(origin, chosen))
                .collect::<Vec<_>>(),
            "beside": choice
                .beside
                .iter()
                .map(|(origin, chosen)| chosen_view(origin, chosen))
                .collect::<Vec<_>>(),
            "keys": choice
                .keys
                .iter()
                .map(|(key, (origin, version))| (
                    key.clone(),
                    json!({ "origin": origin_view(origin), "version": version.to_string() }),
                ))
                .collect::<Map<_, _>>(),
            "warnings": choice
                .warnings
                .iter()
                .map(|warning| js::text(&warning.to_message()))
                .collect::<Vec<_>>(),
            "overridden": choice.overridden.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "overrideProfiles": choice.keys.iter().filter_map(|(key, (origin, version))| {
                Some((key.clone(), json!(choice.override_profile(&project, origin, version)?)))
            }).collect::<Map<_, _>>(),
            "allowConflicts": project
                .allow_conflicts
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        }),
    }))
}

/// `pak.lock` text read, or `None` when the project has none.
pub(crate) fn parse_lock(text: Option<&str>) -> Result<Option<Lock>, JsValue> {
    text.map(|text| lock::parse(text).map_err(|error| js::failure(&lock::failure(&error))))
        .transpose()
}

fn release(name: &str, dependencies: &JsValue) -> Result<Release, JsValue> {
    let name: PackageName = js::package_name(name)?;
    let dependencies = match js::from_js(dependencies)? {
        Value::Null => Vec::new(),
        written => manifest_view::dependencies(&written)?,
    };
    Ok(Release {
        name,
        dependencies,
        has_overrides: false,
    })
}

/// An origin as plain values: `{ kind: "registry", name }`, `{ kind: "github", repo }` or
/// `{ kind: "fixed", source }`.
fn origin_view(origin: &Origin) -> Value {
    match origin {
        Origin::Registry(name) => json!({ "kind": "registry", "name": name.to_string() }),
        Origin::Github(repo) => json!({ "kind": "github", "repo": repo.to_string() }),
        Origin::Fixed(source) => json!({ "kind": "fixed", "source": source }),
    }
}

fn origin_from_js(origin: &JsValue) -> Result<Origin, JsValue> {
    let kind = js::string(origin, "kind")?;
    match kind.as_str() {
        "registry" => Ok(Origin::Registry(js::package_name(&js::string(
            origin, "name",
        )?)?)),
        "github" => Ok(Origin::Github(js::github_repo(&js::string(
            origin, "repo",
        )?)?)),
        "fixed" => Ok(Origin::Fixed(js::string(origin, "source")?)),
        _ => Err(js::shape("an origin of kind registry, github or fixed")),
    }
}

fn need_view(need: &Need) -> Value {
    match need {
        Need::Versions(origin) => json!({ "kind": "versions", "origin": origin_view(origin) }),
        Need::Name(origin, version) => json!({
            "kind": "name",
            "origin": origin_view(origin),
            "version": version.to_string(),
        }),
        Need::Release(origin, version) => json!({
            "kind": "release",
            "origin": origin_view(origin),
            "version": version.to_string(),
        }),
    }
}

fn chosen_view(origin: &Origin, chosen: &Chosen) -> Value {
    json!({
        "origin": origin_view(origin),
        "name": chosen.name.to_string(),
        "version": chosen.version.to_string(),
    })
}
