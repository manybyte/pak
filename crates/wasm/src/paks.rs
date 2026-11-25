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

//! Reading a `.pak` safely, checking installed files, and working out what an install changes in
//! `.paks/` and what a build links, from the files and texts the caller reads.

use std::collections::{BTreeMap, BTreeSet};

use pak_core::install::{self, Package};
use pak_core::lock::{NonEmpty, PackageVersion};
use pak_core::manifest::{self, Manifest};
use pak_core::message::{Message, ToMessage as _};
use pak_core::pack::{self, Build as CoreBuild, Cksum};
use pak_core::paks::{self, IncludeEntry, Installed, Location};
use pak_core::problems::Failure;
use serde_json::{Value, json};
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::{js, manifest as manifest_view, resolve};

/// A package read for installing: its `.pak.json`, its files and their checksum.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct Pak {
    package: Package,
    warnings: Vec<Message>,
}

#[wasm_bindgen]
impl Pak {
    /// Unpacks the `.pak` `bytes`, the file the person named `file`, once every entry is known to
    /// be safe. With `allow_names`, names that clash on macOS or Windows, or that Windows keeps
    /// for devices, unpack with a warning each.
    ///
    /// # Errors
    ///
    /// Throws why the archive is unsafe or names no package, as the command line reports it.
    pub fn read(bytes: &[u8], file: &str, allow_names: bool) -> Result<Pak, JsValue> {
        let (package, names) = install::read_archive(bytes, file, allow_names)
            .map_err(|failure| js::failure(&failure))?;
        let mut warnings = manifest::warnings(&package.manifest_warnings, file);
        warnings.extend(names);
        Ok(Self { package, warnings })
    }

    /// The package `files`, `{ path, bytes }`, hold, as a project folder or a fetched repository
    /// gives them; `file` names it in messages.
    ///
    /// # Errors
    ///
    /// Throws why the files don't make a package.
    #[wasm_bindgen(js_name = fromFiles)]
    pub fn from_files(files: &JsValue, file: &str) -> Result<Pak, JsValue> {
        let package = Package::from_files(js::files_from_js(files)?)
            .map_err(|error| read_failure(&error, file))?;
        let warnings = manifest::warnings(&package.manifest_warnings, file);
        Ok(Self { package, warnings })
    }

    /// The package's name, `@owner/name`.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn name(&self) -> String {
        self.package.name.to_string()
    }

    /// Its version.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn version(&self) -> String {
        self.package.version.to_string()
    }

    /// The checksum of its files, as `pak.lock` records it.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn cksum(&self) -> String {
        self.package.cksum.to_string()
    }

    /// Its `.pak.json` fields, as `readManifest` gives them.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn manifest(&self) -> JsValue {
        js::to_js(&manifest_view::view(&self.package.manifest))
    }

    /// Every file, `{ path, bytes }`, sorted by path.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn files(&self) -> js_sys::Array {
        js::files_to_js(&self.package.files)
    }

    /// What reading it warned about, as the command line shows each.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn warnings(&self) -> Vec<String> {
        js::texts(&self.warnings)
    }

    /// What reading it warned about, each line as the command line prints it.
    #[wasm_bindgen(getter, js_name = warningLines)]
    #[must_use]
    pub fn warning_lines(&self) -> Vec<String> {
        self.warnings
            .iter()
            .map(|warning| pak_core::problems::warning(warning, &pak_core::message::ENGLISH))
            .collect()
    }

    /// Its versioned folder in `.paks/`, `@owner/name@version`.
    #[must_use]
    pub fn folder(&self) -> String {
        paks::folder(&self.package.name, &self.package.version).to_string()
    }

    /// Its link with no version in `.paks/`, `@owner/name`.
    #[must_use]
    pub fn link(&self) -> String {
        paks::link(&self.package.name).to_string()
    }

    /// What its link points at for `header`, one of its build's header folders.
    ///
    /// # Errors
    ///
    /// Throws a header folder that isn't a plain path.
    #[wasm_bindgen(js_name = linkTarget)]
    pub fn link_target(&self, header: &str) -> Result<String, JsValue> {
        Ok(paks::link_target(
            &self.package.name,
            &self.package.version,
            &js::archive_path(header)?,
        ))
    }

    /// Its build with `profile` picked, for the project whose `.pak.json` is `project`; `key`
    /// names the dependency in messages.
    ///
    /// # Errors
    ///
    /// Throws every problem with the project's manifest, or a profile that doesn't fit.
    pub fn build(
        &self,
        key: &str,
        profile: Option<String>,
        project: &str,
    ) -> Result<Build, JsValue> {
        build_package(&self.package, key, profile.as_deref(), &parse(project)?).map(Build)
    }

    /// The package as a path dependency copies it: only `build`'s files, with their checksum.
    #[must_use]
    pub fn copied(&self, build: &Build) -> Pak {
        Self {
            package: self.package.clone().copied(&build.0),
            warnings: self.warnings.clone(),
        }
    }

    /// What its folder in `.paks/` holds with `build`: `{ path, bytes }`.
    #[wasm_bindgen(js_name = installedFiles)]
    #[must_use]
    pub fn installed_files(&self, build: &Build) -> js_sys::Array {
        js::files_to_js(&paks::installed_files(&self.package, &build.0))
    }

    /// The `.pak.json` text with the dependency `pak install <argument>` adds for this package,
    /// read from `location` with `profile` picked: `{ text, key }`. `is_library` is whether the
    /// project has a name and a version.
    ///
    /// # Errors
    ///
    /// Throws a location in the wrong shape, or every problem with the text.
    #[wasm_bindgen(js_name = withDependency)]
    pub fn with_dependency(
        &self,
        text: &str,
        location: &JsValue,
        profile: Option<String>,
        argument: &str,
        is_library: bool,
    ) -> Result<JsValue, JsValue> {
        let location = location_from_js(location)?;
        let (text, key) = install::with_dependency(
            text,
            &location,
            &self.package,
            profile.as_deref(),
            argument,
            is_library,
        )
        .map_err(|error| js::manifest_failure(&error))?;
        Ok(js::to_js(&json!({ "text": text, "key": key })))
    }
}

fn build_package(
    package: &Package,
    key: &str,
    profile: Option<&str>,
    project: &Manifest,
) -> Result<CoreBuild, JsValue> {
    let archive: Vec<_> = package.files.iter().map(|file| &file.path).collect();
    pack::build(&package.manifest, profile, project, &archive).map_err(|error| {
        js::failure(&Failure {
            errors: vec![error.to_message()],
            resolve: error.resolve(key),
        })
    })
}

impl Pak {
    /// `package`, read with `warnings`.
    pub(crate) fn with_warnings(package: Package, warnings: Vec<Message>) -> Self {
        Self { package, warnings }
    }

    /// The package read.
    pub(crate) fn package(&self) -> &Package {
        &self.package
    }
}

/// What one build of a package gets: its files, header folders and kinds.
#[wasm_bindgen]
#[derive(Debug, Clone)]
pub struct Build(CoreBuild);

#[wasm_bindgen]
impl Build {
    /// Each file the build gets, `.pak.json` included, in path order.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn files(&self) -> Vec<String> {
        self.0.files.iter().map(ToString::to_string).collect()
    }

    /// Each header folder, `{ folder, files }`, the first the one its link reaches.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn headers(&self) -> JsValue {
        js::to_js(&Value::Array(
            self.0
                .headers
                .iter()
                .map(|header| {
                    json!({
                        "folder": header.folder.as_str(),
                        "files": header.files.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    })
                })
                .collect(),
        ))
    }

    /// Each file but `.pak.json`, `{ path, kind }`, `kind` `null` when it has none.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn listed(&self) -> JsValue {
        js::to_js(&Value::Array(
            self.0
                .listed
                .iter()
                .map(|(path, kind)| json!({ "path": path.as_str(), "kind": kind }))
                .collect(),
        ))
    }

    /// Sub-lists with no matching alternative, as the command line warns about each.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn warnings(&self) -> Vec<String> {
        js::texts(&self.0.warnings)
    }
}

/// The dependencies an install reads, for [`InstallPlan::plan`].
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct InstallPlan {
    dependencies: Vec<PlannedDependency>,
}

#[derive(Debug)]
struct PlannedDependency {
    key: String,
    location: Location,
    profile: Option<String>,
    package: Package,
    wants: Option<String>,
    is_refreshed: bool,
}

#[wasm_bindgen]
impl InstallPlan {
    /// No dependency yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the dependency `key` on `pak`, read from `location` with `profile` picked; `wants`
    /// is the source as `.pak.json` writes it when it differs, and `refreshed` whether its newest
    /// version was asked for.
    ///
    /// # Errors
    ///
    /// Throws a location in the wrong shape.
    pub fn add(
        &mut self,
        key: &str,
        location: &JsValue,
        profile: Option<String>,
        pak: &Pak,
        wants: Option<String>,
        refreshed: bool,
    ) -> Result<(), JsValue> {
        self.dependencies.push(PlannedDependency {
            key: key.to_owned(),
            location: location_from_js(location)?,
            profile,
            package: pak.package.clone(),
            wants,
            is_refreshed: refreshed,
        });
        Ok(())
    }

    /// Plans an install from the `lock` text, the installed `linked` package IDs, and `present`,
    /// an array of `[package ID, files]` pairs with each folder's `{ path, bytes }` entries.
    /// IDs are `@owner/name@version`; `linked` lists the targets of the version-free links.
    /// `locked` refuses lock changes, `uses` selects candidates, and `project` selects build files.
    /// Returns `{ packages, removed, unlinked, used, lock, savesLock, lines, warnings }`.
    ///
    /// # Errors
    ///
    /// Throws a lock, package or manifest in the wrong shape, or why the install can't go ahead.
    pub fn plan(
        &self,
        lock: Option<String>,
        linked: Vec<String>,
        present: &JsValue,
        locked: bool,
        uses: Vec<String>,
        project: &str,
    ) -> Result<JsValue, JsValue> {
        let project = parse(project)?;
        let lock = resolve::parse_lock(lock.as_deref())?;
        let linked = linked
            .iter()
            .map(|id| package_version(id))
            .collect::<Result<BTreeSet<_>, _>>()?;
        let present = js::array(present, "an array of [package ID, files] pairs")?
            .iter()
            .map(|entry| {
                let pair = js::array(&entry, "a [package ID, files] pair")?;
                let id = pair
                    .get(0)
                    .as_string()
                    .ok_or_else(|| js::shape("a package ID"))?;
                let id = package_version(&id)?;
                let files = js::files_from_js(&pair.get(1))?;
                let profile = self
                    .dependencies
                    .iter()
                    .find(|dep| dep.package.name == id.name && dep.package.version == id.version)
                    .and_then(|dep| {
                        let paths: Vec<_> = files.iter().map(|file| &file.path).collect();
                        paks::installed_profile(&dep.package.manifest, &project, &paths)
                    });
                Ok((
                    id,
                    paks::Present {
                        cksum: install::cksum(&files),
                        profile,
                    },
                ))
            })
            .collect::<Result<BTreeMap<_, _>, JsValue>>()?;
        let installed = self
            .dependencies
            .iter()
            .map(|dependency| {
                let build = build_package(
                    &dependency.package,
                    &dependency.key,
                    dependency.profile.as_deref(),
                    &project,
                )?;
                Ok(paks::installed_cksum(&dependency.package, &build))
            })
            .collect::<Result<Vec<_>, JsValue>>()?;
        let dependencies: Vec<paks::Dependency<'_>> = self
            .dependencies
            .iter()
            .zip(&installed)
            .map(|(dependency, installed)| paks::Dependency {
                key: &dependency.key,
                source: &dependency.location,
                profile: dependency.profile.as_deref(),
                package: &dependency.package,
                installed: installed.as_ref(),
                wants: dependency.wants.as_deref(),
                refreshed: dependency.is_refreshed,
            })
            .collect();
        let plan = paks::plan(
            &dependencies,
            lock.as_ref(),
            &paks::InstallState { present, linked },
            locked,
            paks::Selection {
                uses: &uses,
                overrides: &project.overrides,
            },
        )
        .map_err(|error| js::failure(&paks::failure(&error)))?;
        let id = |id: &PackageVersion| id.to_string();
        Ok(js::to_js(&json!({
            "packages": plan
                .packages
                .iter()
                .map(|(package, writes)| json!({ "package": id(package), "writes": writes }))
                .collect::<Vec<_>>(),
            "removed": plan.removed.iter().map(id).collect::<Vec<_>>(),
            "unlinked": plan.unlinked.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "used": plan
                .used
                .iter()
                .map(|used| json!({
                    "name": used.name.to_string(),
                    "version": used.version.to_string(),
                    "profile": used.profile,
                }))
                .collect::<Vec<_>>(),
            "lock": plan.lock.to_text(),
            "savesLock": plan.saves_lock,
            "lines": plan
                .lines
                .iter()
                .map(|line| json!({ "package": id(&line.package), "text": js::text(&line.text) }))
                .collect::<Vec<_>>(),
            "warnings": js::texts(&plan.warnings),
        })))
    }
}

/// The packages one build links, each with its build, for [`install_includes`], [`install_paths`] and
/// [`install_warnings`].
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct Linked {
    packages: Vec<(Package, CoreBuild)>,
}

#[wasm_bindgen]
impl Linked {
    /// No package yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `pak` with `build`, in `.pak.json` order.
    pub fn add(&mut self, pak: &Pak, build: &Build) {
        self.packages.push((pak.package.clone(), build.0.clone()));
    }
}

impl Linked {
    fn installed(&self) -> Vec<Installed<'_>> {
        self.packages
            .iter()
            .map(|(package, build)| Installed {
                name: &package.name,
                version: &package.version,
                manifest: &package.manifest,
                build,
            })
            .collect()
    }
}

/// The short include folder to replace on install, as `{ folder, entries }`.
/// `folder` is relative to `.paks`. Each entry relative to it is `{ path, target }`
/// for a link whose target is relative to its parent, or `{ path, bytes }` for a stub.
#[wasm_bindgen(js_name = installIncludes)]
#[must_use]
pub fn install_includes(linked: &Linked) -> JsValue {
    let view = paks::include_view(&linked.installed());
    let entries: js_sys::Array = view
        .entries
        .into_iter()
        .map(|(path, entry)| {
            let object = js_sys::Object::new();
            js::set(&object, "path", &JsValue::from_str(path.as_str()));
            match entry {
                IncludeEntry::Link(target) => {
                    js::set(&object, "target", &JsValue::from_str(&target));
                }
                IncludeEntry::Stub(stub) => {
                    js::set(&object, "bytes", &js_sys::Uint8Array::from(stub.as_bytes()));
                }
            }
            JsValue::from(object)
        })
        .collect();
    let result = js_sys::Object::new();
    js::set(&result, "folder", &JsValue::from_str(paks::SHORT_FOLDER));
    js::set(&result, "entries", &entries);
    result.into()
}

/// What `pak path --kind <kind>` prints for `linked` in the project whose `.pak.json` is
/// `project`.
///
/// # Errors
///
/// Throws every problem with the manifest, or the packages that depend on each other in a cycle.
#[wasm_bindgen(js_name = installPaths)]
pub fn install_paths(kind: &str, project: &str, linked: &Linked) -> Result<Vec<String>, JsValue> {
    let project = parse(project)?;
    paks::paths(kind, &project.glossary, &linked.installed())
        .map_err(|cycle| js::problem(cycle.to_message()))
}

/// The warnings for the build of `linked` in the project whose `.pak.json` is `project`:
/// short include conflicts, unmatched alternatives and accepted version conflicts.
///
/// # Errors
///
/// Throws every problem with the manifest.
#[wasm_bindgen(js_name = installWarnings)]
pub fn install_warnings(project: &str, linked: &Linked) -> Result<Vec<String>, JsValue> {
    let project = parse(project)?;
    Ok(js::texts(&paks::warnings(&linked.installed(), &project)))
}

/// Whether the installed `files` match the checksum `pak.lock` records for `id`.
/// Pass an array of `{ path, bytes }`, or null for a missing folder.
///
/// # Errors
///
/// Throws an id, checksum or path in the wrong shape.
#[wasm_bindgen(js_name = verifyInstalled)]
pub fn verify_installed(
    files: &JsValue,
    id: &str,
    cksum: Option<String>,
    installed: Option<String>,
) -> Result<bool, JsValue> {
    let files = (!files.is_null() && !files.is_undefined())
        .then(|| js::files_from_js(files))
        .transpose()?;
    package_version(id)?;
    let checksum = |text: Option<String>| {
        text.map(|text| Cksum::parse(&text).ok_or_else(|| js::shape("a `sha256:` checksum")))
            .transpose()
    };
    Ok(paks::verify(
        files.as_deref(),
        checksum(cksum)?.as_ref(),
        checksum(installed)?.as_ref(),
    ))
}

fn read_failure(error: &install::ReadError, file: &str) -> JsValue {
    js::failure(&Failure {
        errors: vec![error.explain(file)],
        resolve: error.resolve(file),
    })
}

fn parse(project: &str) -> Result<Manifest, JsValue> {
    manifest::parse(project)
        .map(|parsed| parsed.manifest)
        .map_err(|error| js::manifest_failure(&error))
}

fn package_version(text: &str) -> Result<PackageVersion, JsValue> {
    PackageVersion::parse(text).map_err(|_| js::shape("a package id, `@owner/name@version`"))
}

pub(crate) fn location_from_js(location: &JsValue) -> Result<Location, JsValue> {
    match js::string(location, "kind")?.as_str() {
        "file" => Ok(Location::File(js::dependency_path(&js::string(
            location, "path",
        )?)?)),
        "folder" => Ok(Location::Folder(js::dependency_path(&js::string(
            location, "path",
        )?)?)),
        "github" => Ok(Location::Github {
            repo: js::github_repo(&js::string(location, "repo")?)?,
            rev: NonEmpty::new(&js::string(location, "rev")?)
                .ok_or_else(|| js::shape("`rev` as a commit"))?,
            reference: js::string(location, "reference")?,
            is_tag: js::flag(location, "isTag")?,
            fallback: js::flag(location, "fallback")?,
        }),
        _ => Err(js::shape("a location of kind file, folder or github")),
    }
}
