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

//! The commands a host runs on a project it keeps itself: what the words after `pak` ask for, and
//! each step `pak init`, `pak install <pkg>`, `pak remove`, `pak list` and `pak it` take between
//! the files the caller reads and the files it writes, with the lines the command line prints.

use std::collections::BTreeMap;

use pak_core::command::{self, Command};
use pak_core::install::{self, Package};
use pak_core::lock::{self, Lock};
use pak_core::manifest::{self, DependencyPath, Manifest};
use pak_core::message::{ENGLISH, Message};
use pak_core::pack::{self, PackingList};
use pak_core::paks::Location;
use pak_core::problems::{self, Failure};
use pak_core::{init, list};
use serde_json::json;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::js;
use crate::paks::{Pak, location_from_js};

#[wasm_bindgen(typescript_custom_section)]
const COMMAND_TYPES: &str = r#"
export interface ProjectFiles {
    manifest: string;
    lock: string;
    gitignore: string;
}

export type ParsedCommand =
    | { command: "init"; name: string | null }
    | {
          command: "install";
          packages: string[];
          profile: string | null;
          locked: boolean;
          allowVersionConflict: boolean;
          allowFsnames: boolean;
      }
    | { command: "remove"; package: string }
    | { command: "list" }
    | {
          command: "it";
          list: boolean;
          allowLocal: boolean;
          allowScripts: boolean;
          allowFsnames: boolean;
      }
    | { command: "help"; text: string }
    | { command: "create" | "update" | "path" | "outdated" | "info" | "why" | "verify" | "check" };

export interface ProjectStart {
    manifest: string;
    gitignore: string | null;
    lines: string[];
}

export interface ListedEntry {
    path: string;
    kind: "file" | "link" | "special";
}

export interface PackageFile {
    path: string;
    bytes: Uint8Array;
}

export interface PackageLocation {
    kind: "file" | "folder";
    path: string;
}

export interface ChosenFiles {
    files: { source: string; archivePath: string }[];
    warnings: string[];
}

export interface AddedDependencies {
    manifest: string;
    lines: string[];
}

export interface PackedArchive {
    bytes: Uint8Array;
    lines: string[];
}
"#;

/// The files a command reads and writes at the project root: `{ manifest, lock, gitignore }`.
#[wasm_bindgen(js_name = projectFiles, unchecked_return_type = "ProjectFiles")]
#[must_use]
pub fn project_files() -> JsValue {
    js::to_js(&json!({
        "manifest": manifest::FILE_NAME,
        "lock": lock::FILE_NAME,
        "gitignore": init::GITIGNORE,
    }))
}

/// What `args`, the words after `pak`, ask for: `{ command, … }` with the command's own options.
///
/// # Errors
///
/// Throws no command, an unknown command or option, or a command missing what it takes, each
/// with the usage that fixes it.
#[wasm_bindgen(js_name = parseCommand, unchecked_return_type = "ParsedCommand")]
pub fn parse_command(args: Vec<String>) -> Result<JsValue, JsValue> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let parsed = command::parse(&args).map_err(|failure| js::failure(&failure))?;
    Ok(js::to_js(&match parsed {
        Command::Init { name } => json!({ "command": "init", "name": name }),
        Command::Install {
            packages,
            profile,
            options,
        } => json!({
            "command": "install",
            "packages": packages,
            "profile": profile,
            "locked": options.locked,
            "allowVersionConflict": options.allow_version_conflict,
            "allowFsnames": options.allow_fsnames,
        }),
        Command::Remove { package } => json!({ "command": "remove", "package": package }),
        Command::List => json!({ "command": "list" }),
        Command::It(options) => json!({
            "command": "it",
            "list": options.list,
            "allowLocal": options.allow_local,
            "allowScripts": options.allow_scripts,
            "allowFsnames": options.allow_fsnames,
        }),
        Command::Create { .. } => json!({ "command": "create" }),
        Command::Update { .. } => json!({ "command": "update" }),
        Command::Path { .. } => json!({ "command": "path" }),
        Command::Outdated => json!({ "command": "outdated" }),
        Command::Info { .. } => json!({ "command": "info" }),
        Command::Why { .. } => json!({ "command": "why" }),
        Command::Verify => json!({ "command": "verify" }),
        Command::Check => json!({ "command": "check" }),
        Command::Help { command: named } => json!({
            "command": "help",
            "text": command::help(named).as_ref().map(js::text),
        }),
    }))
}

/// The lines the project's `.pak.json`, `manifest` (absent when the project has none), warns
/// about as it is read, each as the command line prints it.
///
/// # Errors
///
/// Throws that there is no `.pak.json`, with `pak init` as the next step, or every problem with
/// it.
#[wasm_bindgen(js_name = loadProject)]
pub fn load_project(manifest: Option<String>) -> Result<Vec<String>, JsValue> {
    let (_, warnings) =
        manifest::load(manifest.as_deref()).map_err(|failure| js::failure(&failure))?;
    Ok(warning_lines(&warnings))
}

/// What `pak init` writes for a project named `name`, when one is given, whose `.gitignore` reads
/// `gitignore`, empty when it has none: `{ manifest, gitignore, lines }`, `gitignore` `null` when
/// the one there already keeps installs out.
///
/// # Errors
///
/// Throws a name that breaks a rule, or that the project already has a `.pak.json`.
#[wasm_bindgen(js_name = startProject, unchecked_return_type = "ProjectStart")]
pub fn start_project(
    name: Option<String>,
    manifest_exists: bool,
    gitignore: &str,
) -> Result<JsValue, JsValue> {
    let start = init::start(name.as_deref(), manifest_exists, gitignore)
        .map_err(|failure| js::failure(&failure))?;
    Ok(project_start(&start))
}

/// What `pak install` naming `packages` writes first in a folder with no `.pak.json`, whose
/// `.gitignore` reads `gitignore`: the start `pak init` with no name makes, `{ manifest,
/// gitignore, lines }`, kept even when the install then fails.
///
/// # Errors
///
/// Throws that there is no `.pak.json`, with `pak init` as the next step, when `packages` is
/// empty: there is nothing to install.
#[wasm_bindgen(js_name = startForInstall, unchecked_return_type = "ProjectStart")]
pub fn start_for_install(packages: Vec<String>, gitignore: &str) -> Result<JsValue, JsValue> {
    let start = init::for_install(&packages, gitignore).map_err(|failure| js::failure(&failure))?;
    Ok(project_start(&start))
}

/// The project's `.gitignore` text, `gitignore`, with the install folder added, or absent when a
/// line of it already keeps installs out.
#[wasm_bindgen(js_name = ignoreInstalls)]
#[must_use]
pub fn ignore_installs(gitignore: &str) -> Option<String> {
    init::ignore_installs(gitignore)
}

/// The path `argument` of `pak install` names a package on this machine at, relative to the
/// project.
///
/// # Errors
///
/// Throws an argument that names no local package, or a path that breaks a rule.
#[wasm_bindgen(js_name = localPath)]
pub fn local_path(argument: &str) -> Result<String, JsValue> {
    install::local_path(argument)
        .map(|path| path.to_string())
        .map_err(|failure| js::failure(&failure))
}

/// Whether `argument` of `pak install` names a GitHub source, `github:owner/repo`.
#[wasm_bindgen(js_name = isGithubArgument)]
#[must_use]
pub fn is_github_argument(argument: &str) -> bool {
    manifest::is_github_argument(argument)
}

/// The package in the `.pak` file at `path`, from its `bytes`, absent when there is no file
/// there. With `allow_names`, names that clash on macOS or Windows, or that Windows keeps for
/// devices, read with a warning each.
///
/// # Errors
///
/// Throws that there is nothing at `path`, or why the archive can't be installed.
#[wasm_bindgen(js_name = readPakFile)]
pub fn read_pak_file(
    path: &str,
    bytes: Option<Vec<u8>>,
    allow_names: bool,
) -> Result<Pak, JsValue> {
    let Some(bytes) = bytes else {
        return Err(js::failure(&install::not_found(path)));
    };
    Pak::read(&bytes, path, allow_names)
}

/// A package's project folder on this machine, read for `pak install <path>` with one profile.
#[wasm_bindgen]
pub struct Folder {
    path: DependencyPath,
    copied: Manifest,
    list: PackingList,
}

#[wasm_bindgen]
impl Folder {
    /// The folder at `path`, relative to the project, whose `.pak.json` reads `manifest`, absent
    /// when it has none, keeping only `profile` of its profiles.
    ///
    /// # Errors
    ///
    /// Throws a path that breaks a rule, a folder with no `.pak.json`, or every problem with it.
    #[wasm_bindgen(constructor)]
    pub fn new(
        path: &str,
        manifest: Option<String>,
        profile: Option<String>,
    ) -> Result<Folder, JsValue> {
        let path = js::dependency_path(path)?;
        let copied = install::folder_manifest(&path, manifest.as_deref(), profile.as_deref())
            .map_err(|failure| js::failure(&failure))?;
        let list = PackingList::new(&copied);
        Ok(Self { path, copied, list })
    }

    /// Whether the caller should list `path`, relative to the folder.
    #[must_use]
    pub fn wants(&self, path: &str) -> bool {
        self.list.wants(path)
    }

    /// The files the folder gives the install, from `entries`, what it lists as `{ path, kind }`:
    /// `{ files, warnings }`, each file `{ source, archivePath }`, each warning a line as the
    /// command line prints it.
    ///
    /// # Errors
    ///
    /// Throws every problem packing finds, said to be in the folder.
    #[wasm_bindgen(unchecked_return_type = "ChosenFiles")]
    pub fn choose(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ListedEntry[]")] entries: &JsValue,
        allow_names: bool,
    ) -> Result<JsValue, JsValue> {
        let shown = self.path.to_string();
        let entries = crate::pack::listing(entries)?
            .into_iter()
            .map(|(path, kind)| pack::entry(&path, kind).map_err(|failure| failure.within(&shown)))
            .collect::<Result<Vec<_>, Failure>>()
            .map_err(|failure| js::failure(&failure))?;
        let (selection, names) =
            install::folder_files(&self.path, &self.copied, &entries, allow_names)
                .map_err(|failure| js::failure(&failure))?;
        Ok(js::to_js(&json!({
            "files": crate::pack::packed_files(&selection),
            "warnings": warning_lines(&names),
        })))
    }

    /// The package the folder's chosen `files`, `{ path, bytes }`, make.
    ///
    /// # Errors
    ///
    /// Throws a `.pak.json` with no name or version, saying what to add, or why the files don't
    /// make a package.
    pub fn package(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PackageFile[]")] files: &JsValue,
    ) -> Result<Pak, JsValue> {
        let package = install::folder_package(&self.path, js::files_from_js(files)?)
            .map_err(|failure| js::failure(&failure))?;
        let file = format!("{}/{}", self.path, manifest::FILE_NAME);
        let warnings = manifest::warnings(&package.manifest_warnings, &file);
        Ok(Pak::with_warnings(package, warnings))
    }
}

/// The packages `pak install <pkg>...` adds, in the order named.
#[wasm_bindgen]
#[derive(Default)]
pub struct Adding(Vec<(Location, Package, String)>);

#[wasm_bindgen]
impl Adding {
    /// Nothing added yet.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `pak`, read from `location`, `{ kind: "file" | "folder", path }`, as `argument` names
    /// it.
    ///
    /// # Errors
    ///
    /// Throws a location in the wrong shape.
    pub fn add(
        &mut self,
        pak: &Pak,
        #[wasm_bindgen(unchecked_param_type = "PackageLocation")] location: &JsValue,
        argument: &str,
    ) -> Result<(), JsValue> {
        self.0.push((
            location_from_js(location)?,
            pak.package().clone(),
            argument.to_owned(),
        ));
        Ok(())
    }

    /// The project's `.pak.json` text, `manifest`, with every package added, `profile` going to
    /// each that has profiles: `{ manifest, lines }`, a line for each dependency added. A package
    /// with profiles and none picked stops it, as in a command line nobody can answer.
    ///
    /// # Errors
    ///
    /// Throws a package that needs a profile, or every problem with the text.
    #[wasm_bindgen(unchecked_return_type = "AddedDependencies")]
    pub fn write(&self, manifest: &str, profile: Option<String>) -> Result<JsValue, JsValue> {
        let project = parse(manifest)?;
        let named: Vec<(Location, &Package, &str)> = self
            .0
            .iter()
            .map(|(location, package, argument)| (location.clone(), package, argument.as_str()))
            .collect();
        let (text, added) =
            install::add(manifest, &project, &named, profile.as_deref(), |_| Ok(None))
                .map_err(|failure| js::failure(&failure))?;
        parse(&text)?;
        let lines: Vec<Message> = added
            .iter()
            .filter_map(|added| {
                let (_, package, _) = named
                    .iter()
                    .find(|(_, package, _)| package.name == added.name)?;
                Some(install::added(
                    &added.key,
                    &package.id(),
                    &added.location,
                    added.profile.as_deref(),
                    package.manifest.version.as_ref(),
                ))
            })
            .collect();
        Ok(js::to_js(&json!({
            "manifest": text,
            "lines": js::texts(&lines),
        })))
    }
}

/// The project's `.pak.json` text, `manifest`, without the dependency `package` names, by its key
/// or its full name; `lock` is the project's `pak.lock`, absent when it has none.
///
/// # Errors
///
/// Throws every problem with either text, or a name that is no dependency or names several.
#[wasm_bindgen(js_name = removeDependency)]
pub fn remove_dependency(
    manifest: &str,
    lock: Option<String>,
    package: &str,
) -> Result<String, JsValue> {
    let project = parse(manifest)?;
    let lock = match lock {
        Some(text) => lock::parse(&text).map_err(|error| js::failure(&lock::failure(&error)))?,
        None => Lock::default(),
    };
    let key = manifest::dependency_key(&project, &lock, package, "remove")
        .map_err(|failure| js::failure(&failure))?;
    let text = manifest::without_dependency(manifest, key)
        .map_err(|error| js::manifest_failure(&error))?;
    parse(&text)?;
    Ok(text)
}

/// The lines `pak list` prints for the project whose `.pak.json` is `manifest`, before anything
/// is installed.
///
/// # Errors
///
/// Throws every problem with the text, or a dependency the tree can't place.
#[wasm_bindgen(js_name = listDependencies)]
pub fn list_dependencies(manifest: &str) -> Result<Vec<String>, JsValue> {
    let project = parse(manifest)?;
    let lines = list::tree(&project, &Lock::default(), &BTreeMap::new())
        .map_err(|error| js::failure(&error.failure()))?;
    Ok(js::texts(&lines))
}

/// The `.pak` file, relative to the project, that `pak it` reads to name the release to depend on
/// when a dependency on a `.pak` file stops it, for the project whose `.pak.json` is `manifest`;
/// absent when it depends on none.
///
/// # Errors
///
/// Throws every problem with the text.
#[wasm_bindgen(js_name = releaseFile)]
pub fn release_file(manifest: &str) -> Result<Option<String>, JsValue> {
    Ok(pack::release_file(&parse(manifest)?).map(ToString::to_string))
}

/// `pak it` on a project: its manifest, checked to pack, and the archive it writes.
#[wasm_bindgen]
pub struct Packing {
    manifest: Manifest,
    file_name: String,
    list: PackingList,
}

#[wasm_bindgen]
impl Packing {
    /// The project in the folder named `folder`, whose `.pak.json` reads `manifest`, once nothing
    /// in it stops packing. A dependency on a `.pak` file stops it unless `allow_local`;
    /// `release` holds the bytes of the file [`release_file`] names, absent when there is none, so
    /// the stop names the release to depend on instead.
    ///
    /// # Errors
    ///
    /// Throws a manifest with no name or version, saying what to add, a pattern that doesn't
    /// parse, or each dependency on a `.pak` file.
    #[wasm_bindgen(constructor)]
    pub fn new(
        manifest: &str,
        folder: &str,
        allow_local: bool,
        release: Option<Vec<u8>>,
    ) -> Result<Packing, JsValue> {
        let manifest = parse(manifest)?;
        let file_name = pack::packable(&manifest, folder, allow_local, |path| {
            install::read_archive(&release?, path.as_str(), false)
                .ok()
                .map(|(package, _)| package)
        })
        .map(pack::file_name)
        .map_err(|failure| js::failure(&failure))?;
        let list = PackingList::new(&manifest);
        Ok(Self {
            manifest,
            file_name,
            list,
        })
    }

    /// The archive's name, `<name>.pak`, written at the project root.
    #[wasm_bindgen(getter, js_name = fileName)]
    #[must_use]
    pub fn file_name(&self) -> String {
        self.file_name.clone()
    }

    /// The project's `prepack` script, which runs before packing, when it has one.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn prepack(&self) -> Option<String> {
        self.manifest.scripts.prepack.clone()
    }

    /// Whether the caller should list `path`, relative to the project.
    #[must_use]
    pub fn wants(&self, path: &str) -> bool {
        self.list.wants(path)
    }

    /// The files the archive holds, from `entries`, the project listed as `{ path, kind }`:
    /// `{ files, warnings }`, each file `{ source, archivePath }` in archive order, each warning a
    /// line as the command line prints it. With `allow_names`, names that clash on macOS or
    /// Windows, or that Windows keeps for devices, pack with a warning each.
    ///
    /// # Errors
    ///
    /// Throws every problem packing finds.
    #[wasm_bindgen(unchecked_return_type = "ChosenFiles")]
    pub fn choose(
        &self,
        #[wasm_bindgen(unchecked_param_type = "ListedEntry[]")] entries: &JsValue,
        allow_names: bool,
    ) -> Result<JsValue, JsValue> {
        let entries = crate::pack::listing(entries)?
            .into_iter()
            .map(|(path, kind)| pack::entry(&path, kind))
            .collect::<Result<Vec<_>, Failure>>()
            .map_err(|failure| js::failure(&failure))?;
        let name = self
            .manifest
            .name
            .as_ref()
            .ok_or_else(|| js::shape("a manifest checked to pack"))?;
        let (selection, names) = pack::choose_project(&self.manifest, name, &entries, allow_names)
            .map_err(|failure| js::failure(&failure))?;
        Ok(js::to_js(&json!({
            "files": crate::pack::packed_files(&selection),
            "warnings": warning_lines(&names),
        })))
    }

    /// The archive of `files`, `{ path, bytes }` in archive order: `{ bytes, lines }`, the zip
    /// and the lines `pak it` prints, the packed line and the checksum; with `list`, every packed
    /// file after them.
    ///
    /// # Errors
    ///
    /// Throws a path that breaks a rule, or that the archive can't be built.
    #[wasm_bindgen(unchecked_return_type = "PackedArchive")]
    pub fn write(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PackageFile[]")] files: &JsValue,
        list: bool,
    ) -> Result<JsValue, JsValue> {
        let files = js::files_from_js(files)?;
        let listed: Vec<_> = files
            .iter()
            .map(|file| (&file.path, file.bytes.as_slice()))
            .collect();
        let archive =
            pack::write(&listed).map_err(|_| js::failure(&pack::cant_build(&self.file_name)))?;
        let mut lines = vec![
            js::text(&pack::packed(
                &self.file_name,
                &self.manifest,
                files.len(),
                archive.bytes.len(),
            )),
            archive.cksum.as_str().to_owned(),
        ];
        if list {
            lines.extend(files.iter().map(|file| format!("  {}", file.path)));
        }
        let written = js::to_js(&json!({ "lines": lines }));
        js::set(
            &written,
            "bytes",
            &js_sys::Uint8Array::from(archive.bytes.as_slice()),
        );
        Ok(written)
    }
}

fn project_start(start: &init::Start) -> JsValue {
    js::to_js(&json!({
        "manifest": start.manifest,
        "gitignore": start.gitignore,
        "lines": js::texts(&start.lines),
    }))
}

fn warning_lines(warnings: &[Message]) -> Vec<String> {
    warnings
        .iter()
        .map(|warning| problems::warning(warning, &ENGLISH))
        .collect()
}

fn parse(manifest: &str) -> Result<Manifest, JsValue> {
    manifest::parse(manifest)
        .map(|parsed| parsed.manifest)
        .map_err(|error| js::manifest_failure(&error))
}
