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

//! `pak install`: reads the package each dependency names and checks it against `pak.lock`,
//! then writes `.paks/` (each package's folder and link, and the short include view) and
//! `pak.lock`. Every read and check comes before the first write. A dependency is a `.pak` file
//! or a package's folder on this machine. `pak install <pkg>...` first adds the packages it
//! names to `.pak.json`, which it saves with `pak.lock`, starting the project first when there
//! is none.

#[cfg(test)]
mod tests;

mod github;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read as _};
use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::install::{Limits, Package, Unpacked};
use pak_core::lock::{Lock, PackageVersion};
use pak_core::manifest::{self, Dependency, DependencyPath, Manifest, Source};
use pak_core::message::{Id, Message, ToMessage, io_reason};
use pak_core::pack::{self, ArchivePath, Build, Cksum};
use pak_core::paks::{
    self, Dependency as ReadDependency, IncludeEntry, InstallState, Installed, Location, Plan,
    SHORT_FOLDER,
};

use crate::github::Reader;
use crate::output::{self, Failure};
use crate::{init, installed, lockfile, path, project, save};

pub use pak_core::command::InstallOptions as Options;

/// Installs what the project at `root` depends on; `locked` fails instead of changing
/// `pak.lock`.
pub fn run(root: &Path, options: Options) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let installed = install(root, &parsed.manifest, options, None, None, &Reader::new())?;
    report(&installed);
    Ok(())
}

fn report(plan: &Plan) {
    if plan.lines.is_empty() {
        output::done(&Message::new(Id::UpToDate));
    }
    for line in &plan.lines {
        output::done(&line.text);
    }
    for warning in &plan.warnings {
        output::warning(warning);
    }
}

/// Adds the packages at `arguments`, each a `./` or `../` path to a `.pak` file or a package's
/// folder, to the project at `root`, and installs: one resolve and one `pak.lock` write, and
/// nothing added when any of them fails. `profile` goes to each package that has profiles; one that has profiles when
/// none is given is asked for in a terminal. A folder with no `.pak.json` is started first, as
/// `pak init` would, and stays started when the install then fails.
pub fn add(
    root: &Path,
    arguments: &[&str],
    profile: Option<&str>,
    options: Options,
) -> Result<(), Failure> {
    init::for_install(root, arguments)?;
    let (text, project) = project::load(root)?;
    let reader = Reader::new();
    let named = arguments
        .iter()
        .map(|argument| {
            if manifest::is_github_argument(argument) {
                let source = manifest::github_argument(argument)?;
                let dependency = Dependency {
                    key: "package".to_owned(),
                    source,
                    profile: profile.map(str::to_owned),
                };
                let fetched = github::named(dependency, &reader, options.allow_fsnames)?;
                Ok((fetched.location, fetched.package))
            } else {
                let source = local(root, argument)?;
                let (package, _) =
                    read_local_with_names(root, &source, profile, options.allow_fsnames)?;
                Ok((source, package))
            }
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let sources: Vec<(Location, &Package, &str)> = named
        .iter()
        .zip(arguments)
        .map(|((source, package), argument)| (source.clone(), package, *argument))
        .collect();
    let (text, added) =
        pak_core::install::add(&text, &project.manifest, &sources, profile, |question| {
            output::ask(question).map_err(|_| Failure::new(Message::new(Id::NoAnswer)).into())
        })?;
    let parsed = manifest::parse(&text)?;
    let refresh = added.iter().map(|added| added.key.clone()).collect();
    let plan = install(
        root,
        &parsed.manifest,
        options,
        Some(&text),
        Some(&refresh),
        &reader,
    )?;

    for warning in &plan.warnings {
        output::warning(warning);
    }
    // What the install read, so each line names the build `pak.lock` records.
    let mut ids = Vec::new();
    for added in &added {
        let id = plan
            .packages
            .iter()
            .map(|(id, _)| id)
            .find(|id| id.name == added.name)
            .expect("the install reads every dependency");
        let declared_version = named
            .iter()
            .find(|(_, package)| package.name == added.name)
            .and_then(|(_, package)| package.manifest.version.as_ref());
        output::done(&pak_core::install::added(
            &added.key,
            id,
            &added.location,
            added.profile.as_deref(),
            declared_version,
        ));
        ids.push(id);
    }
    for line in plan
        .lines
        .iter()
        .filter(|line| !ids.contains(&&line.package))
    {
        output::done(&line.text);
    }
    Ok(())
}

/// Removes the dependency named by its key or full package name, without reopening its source.
pub fn remove(root: &Path, package: &str) -> Result<(), Failure> {
    let (text, parsed) = project::load(root)?;
    let lock = lockfile::read(root)?.unwrap_or_default();
    let key = manifest::dependency_key(&parsed.manifest, &lock, package, "remove")?;
    let text = manifest::without_dependency(&text, key)?;
    let parsed = manifest::parse(&text)?;
    let installed = install(
        root,
        &parsed.manifest,
        Options::default(),
        Some(&text),
        Some(&BTreeSet::new()),
        &Reader::new(),
    )?;
    report(&installed);
    Ok(())
}

/// Re-reads the named dependency, or every dependency, preserving all other installed copies.
pub fn update(root: &Path, package: Option<&str>) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let lock = lockfile::read(root)?.unwrap_or_default();
    let refresh = package
        .map(|package| {
            manifest::dependency_key(&parsed.manifest, &lock, package, "update")
                .map(|key| BTreeSet::from([key.to_owned()]))
        })
        .transpose()?
        .unwrap_or_else(|| {
            parsed
                .manifest
                .dependencies
                .iter()
                .map(|dependency| dependency.key.clone())
                .chain(lock.packages().keys().map(|id| id.name.to_string()))
                .collect()
        });
    let installed = install(
        root,
        &parsed.manifest,
        Options::default(),
        None,
        Some(&refresh),
        &Reader::new(),
    )?;
    report(&installed);
    Ok(())
}

/// Where `argument` names a package on this machine: a folder, or else a `.pak` file.
pub fn local(root: &Path, argument: &str) -> Result<Location, Failure> {
    let path = pak_core::install::local_path(argument)?;
    Ok(if root.join(path.as_str()).is_dir() {
        Location::Folder(path)
    } else {
        Location::File(path)
    })
}

/// A dependency's package, read from its `.pak` file or folder, and what the project's build
/// gets of it.
struct Read {
    key: String,
    source: Location,
    profile: Option<String>,
    package: Package,
    build: Build,
    installed: Option<Cksum>,
    warnings: Vec<Message>,
}

/// Reads the `.pak` file at `path`, relative to `root`, into its package.
pub fn read_package(root: &Path, path: &DependencyPath) -> Result<Package, Failure> {
    read_package_with_names(root, path, false).map(|(package, _)| package)
}

fn read_package_with_names(
    root: &Path,
    path: &DependencyPath,
    allow_fsnames: bool,
) -> Result<(Package, Vec<Message>), Failure> {
    let file = fs::File::open(root.join(path.as_str())).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            pak_core::install::not_found(path.as_str()).into()
        } else {
            cant_read(path.to_string(), &error)
        }
    })?;
    let mut bytes = Vec::new();
    file.take(Limits::default().package + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| cant_read(path.to_string(), &error))?;
    read_archive(&bytes, &path.to_string(), allow_fsnames)
}

fn read_archive(
    bytes: &[u8],
    file: &str,
    allow_fsnames: bool,
) -> Result<(Package, Vec<Message>), Failure> {
    let (package, names) = pak_core::install::read_archive(bytes, file, allow_fsnames)?;
    manifest_warnings(&package, file);
    Ok((package, names))
}

fn manifest_warnings(package: &Package, file: &str) {
    for warning in manifest::warnings(&package.manifest_warnings, file) {
        output::warning(&warning);
    }
}

/// Reads the package at `source`, relative to `root`; from a folder, with `profile`'s files.
pub fn read_local(
    root: &Path,
    source: &Location,
    profile: Option<&str>,
) -> Result<Package, Failure> {
    match source {
        Location::File(path) => read_package(root, path),
        Location::Folder(path) => read_folder(root, path, profile),
        Location::Github { .. } => unreachable!("GitHub archives use the repository reader"),
    }
}

fn read_local_with_names(
    root: &Path,
    source: &Location,
    profile: Option<&str>,
    allow_fsnames: bool,
) -> Result<(Package, Vec<Message>), Failure> {
    match source {
        Location::File(path) => read_package_with_names(root, path, allow_fsnames),
        Location::Folder(path) => read_folder_with_names(root, path, profile, allow_fsnames),
        Location::Github { .. } => unreachable!("GitHub archives use the repository reader"),
    }
}

/// Reads the package in the project folder at `path`, relative to `root`, as it is now: the
/// files `pak it` would pack from its `files` and `profile`, never another profile's, so one not
/// built yet doesn't stop the install.
fn read_folder(
    root: &Path,
    path: &DependencyPath,
    profile: Option<&str>,
) -> Result<Package, Failure> {
    read_folder_with_names(root, path, profile, false).map(|(package, _)| package)
}

fn read_folder_with_names(
    root: &Path,
    path: &DependencyPath,
    profile: Option<&str>,
    allow_fsnames: bool,
) -> Result<(Package, Vec<Message>), Failure> {
    let folder = root.join(path.as_str());
    let file = format!("{path}/{}", manifest::FILE_NAME);
    let text = match fs::read_to_string(folder.join(manifest::FILE_NAME)) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(cant_read(file, &error)),
    };
    let copied = pak_core::install::folder_manifest(path, text.as_deref(), profile)?;
    let shown = path.to_string();
    let entries = project::list(&folder, &copied, &[]).map_err(|failure| failure.within(&shown))?;
    let (selection, names) =
        pak_core::install::folder_files(path, &copied, &entries, allow_fsnames)?;
    let text = text.unwrap_or_default();
    let files =
        project::read(&folder, &text, &selection).map_err(|failure| failure.within(&shown))?;
    let package = pak_core::install::folder_package(path, files)?;
    manifest_warnings(&package, &file);
    Ok((package, names))
}

/// Installs `manifest`'s dependencies into the project at `root`, and returns what it did.
/// `manifest_text`, when given, is saved as `.pak.json` just before `pak.lock`, so a failed save
/// leaves `pak.lock` as it was.
///
/// Writes the package folders and links, then `.pak.json` and `pak.lock`, then cleans up
/// unused folders and links.
fn install(
    root: &Path,
    manifest: &Manifest,
    options: Options,
    manifest_text: Option<&str>,
    refresh: Option<&BTreeSet<String>>,
    reader: &Reader,
) -> Result<Plan, Failure> {
    let lock = lockfile::read(root)?;
    let local = read_all(
        root,
        manifest,
        lock.as_ref(),
        refresh,
        options.allow_fsnames,
    )?;
    let mut resolved = github::read_all(
        root,
        local,
        manifest,
        lock.as_ref(),
        refresh,
        reader,
        options,
    )?;
    let mut read = Vec::new();
    for fetched in std::mem::take(&mut resolved.packages) {
        read.push(read_build(
            manifest,
            &fetched.dependency,
            fetched.location,
            fetched.package,
        )?);
    }
    let linked = installed::links(root)?
        .into_iter()
        .filter_map(|(name, path)| installed::linked(&name, &path))
        .collect();
    let mut present = BTreeMap::new();
    for read in &read {
        if let Some(folder) = installed::present(
            root,
            &read.package,
            &read.build,
            manifest,
            read.installed.as_ref(),
            options.allow_fsnames,
        )? {
            present.insert(read.package.id(), folder);
        }
    }
    let state = InstallState { present, linked };
    let wants = written_sources(manifest, &read);
    let dependencies = plan_input(&read, &wants, refresh);
    let mut plan = paks::plan(
        &dependencies,
        lock.as_ref(),
        &state,
        options.locked,
        paks::Selection {
            uses: &resolved.uses,
            overrides: &manifest.overrides,
        },
    )
    .map_err(|error| Failure::from(paks::failure(&error)))?;

    check_peers(manifest, &read, &plan, options, &mut resolved)?;
    let manifest_text = match (manifest_text, resolved.accepted_conflicts.as_slice()) {
        (text, []) => text.map(str::to_owned),
        (text, accepted) => {
            let text = text.map_or_else(
                || project::load(root).map(|(text, _)| text),
                |text| Ok(text.to_owned()),
            )?;
            Some(manifest::with_allowed_conflicts(&text, accepted)?)
        }
    };

    let include_warnings = save::transaction(
        root,
        &[
            INSTALL_FOLDER,
            manifest::FILE_NAME,
            pak_core::lock::FILE_NAME,
        ],
        || write_install(root, manifest, &read, &plan, manifest_text.as_deref()),
    )?;
    warn_install(&plan, &resolved.warnings, &read);
    plan.warnings = include_warnings;
    Ok(plan)
}

fn write_install(
    root: &Path,
    manifest: &Manifest,
    read: &[Read],
    plan: &Plan,
    manifest_text: Option<&str>,
) -> Result<Vec<Message>, Failure> {
    let paks = root.join(INSTALL_FOLDER);
    let folder = |id: &PackageVersion| paks.join(paks::folder(&id.name, &id.version).as_str());
    for (id, write) in &plan.packages {
        if let Some(read) = read.iter().find(|read| read.package.id() == *id)
            && *write
        {
            installed::write(&folder(id), &installed_files(read))
                .map_err(|error| error.failure(root))?;
        }
    }
    let mut used: Vec<&Read> = plan
        .used
        .iter()
        .filter_map(|used| {
            read.iter()
                .find(|read| used.name == read.package.name && used.version == read.package.version)
        })
        .collect();
    used.sort_by_key(|read| path::position(manifest, Some(&plan.lock), &read.package.name));
    for read in &used {
        set_link(&paks, read)?;
    }
    let include_warnings = write_includes(root, &paks, &used)?;
    if let Some(text) = manifest_text {
        project::save(root, text)?;
    }
    if plan.saves_lock {
        lockfile::save(root, &plan.lock)?;
    }
    for id in &plan.removed {
        save::remove_folder(&folder(id))
            .map_err(|error| cant_remove(shown(&folder(id), &paks), &error))?;
    }
    for name in &plan.unlinked {
        unlink(&paks.join(paks::link(name).as_str()))?;
    }
    for id in &plan.removed {
        // Only an owner folder left empty goes; one still holding a package refuses.
        if let Some(owner) = folder(id).parent() {
            let _ = fs::remove_dir(owner);
        }
    }
    Ok(include_warnings)
}

fn warn_install(plan: &Plan, resolved_warnings: &[Message], read: &[Read]) {
    for warning in plan.warnings.iter().chain(resolved_warnings) {
        output::warning(warning);
    }
    for dependency in read {
        for warning in &dependency.warnings {
            output::warning(
                &Message::new(Id::InFile)
                    .with("file", dependency.source.shown())
                    .with("problem", warning.clone()),
            );
        }
    }
}

fn check_peers(
    manifest: &Manifest,
    read: &[Read],
    plan: &Plan,
    options: Options,
    resolved: &mut github::Resolved,
) -> Result<(), Failure> {
    let packages: Vec<_> = read
        .iter()
        .map(|read| (read.key.as_str(), &read.package))
        .collect();
    let (accepted, warnings) = pak_core::install::peers(
        manifest,
        &packages,
        &plan.used,
        options.allow_version_conflict,
    )
    .map_err(|error| {
        let mut failure = Failure::many(error.messages());
        if let Some(step) = error
            .problems()
            .iter()
            .find_map(pak_core::install::PeerProblem::resolve)
        {
            failure = failure.resolve(step);
        }
        failure
    })?;
    resolved.accepted_conflicts.extend(accepted);
    resolved.warnings.extend(warnings);
    Ok(())
}

/// Each read dependency's `github:` source as `.pak.json` writes it, for messages.
fn written_sources(manifest: &Manifest, read: &[Read]) -> Vec<Option<String>> {
    read.iter()
        .map(|read| {
            manifest
                .dependencies
                .iter()
                .find(|dependency| dependency.key == read.key)
                .and_then(|dependency| dependency.source.github_written())
        })
        .collect()
}

/// The planner's view of each read dependency.
fn plan_input<'a>(
    read: &'a [Read],
    wants: &'a [Option<String>],
    refresh: Option<&BTreeSet<String>>,
) -> Vec<ReadDependency<'a>> {
    read.iter()
        .zip(wants)
        .map(|(read, wants)| ReadDependency {
            key: &read.key,
            source: &read.source,
            profile: read.profile.as_deref(),
            package: &read.package,
            installed: read.installed.as_ref(),
            wants: wants.as_deref(),
            refreshed: refresh.is_some_and(|keys| keys.contains(&read.key)),
        })
        .collect()
}

fn installed_files(read: &Read) -> Vec<Unpacked> {
    paks::installed_files(&read.package, &read.build)
}

/// Local sources the resolver needs to identify the project's dependencies.
fn read_all(
    root: &Path,
    manifest: &Manifest,
    lock: Option<&Lock>,
    refresh: Option<&BTreeSet<String>>,
    allow_fsnames: bool,
) -> Result<Vec<(github::Fetched, Vec<Message>)>, Failure> {
    manifest
        .dependencies
        .iter()
        .filter(|dependency| match &dependency.source {
            Source::Registry { name, .. } | Source::Path { name, .. } => !manifest
                .overrides
                .iter()
                .any(|entry| entry.key == name.to_string()),
            Source::Github { .. } => false,
            Source::File { .. } => true,
        })
        .map(|dependency| {
            let (source, named) = match &dependency.source {
                Source::File { path } => (Location::File(path.clone()), None),
                Source::Path { name, path, .. } => (Location::Folder(path.clone()), Some(name)),
                Source::Github { .. } => unreachable!("GitHub sources were fetched together"),
                Source::Registry { name, .. } => {
                    return Err(Failure::new(
                        Message::new(Id::LocalOnly).with("source", name.to_string()),
                    ));
                }
            };
            if refresh.is_some_and(|keys| !keys.contains(dependency.key.as_str())) {
                let read = read_installed(root, manifest, dependency, source, lock)?;
                return Ok((
                    github::Fetched {
                        dependency: dependency.clone(),
                        location: read.source,
                        package: read.package,
                    },
                    read.warnings,
                ));
            }
            let path = source.path().expect("local dependencies have a path");
            if !root.join(path.as_str()).exists()
                && (matches!(source, Location::File(_))
                    || lock.is_some_and(|lock| lock.dependency(&dependency.key).is_some()))
            {
                let missing = Failure::new(Message::new(Id::NotFound).with("path", source.shown()));
                let version = match &dependency.source {
                    Source::Path { version, .. } => version.as_ref(),
                    _ => None,
                };
                return Err(match install_again(&dependency.key, version) {
                    Some(step) => missing.resolve(step),
                    None => missing,
                });
            }
            let (package, warnings) =
                read_local_with_names(root, &source, dependency.profile.as_deref(), allow_fsnames)?;
            if let Some(name) = named
                && package.name != *name
            {
                return Err(Failure::new(
                    Message::new(Id::HoldsOther)
                        .with("path", source.shown())
                        .with("found", package.name.to_string())
                        .with("wanted", name.to_string()),
                )
                .resolve(
                    Message::new(Id::NameDependency).with("package", package.name.to_string()),
                ));
            }
            let package = if manifest
                .overrides
                .iter()
                .any(|entry| entry.key == package.name.to_string())
            {
                package
            } else {
                read_build(manifest, dependency, source.clone(), package)?.package
            };
            Ok((
                github::Fetched {
                    dependency: dependency.clone(),
                    location: source,
                    package,
                },
                warnings,
            ))
        })
        .collect()
}

/// Reads a dependency's installed copy so a targeted command leaves its source changes alone.
fn read_installed(
    root: &Path,
    manifest: &Manifest,
    dependency: &Dependency,
    source: Location,
    lock: Option<&Lock>,
) -> Result<Read, Failure> {
    let Some((id, record)) = lock
        .and_then(|lock| Some((lock.dependency(&dependency.key)?, lock)))
        .and_then(|(id, lock)| Some((id, lock.packages().get(id)?)))
    else {
        return Err(Failure::new(
            Message::new(Id::NotInstalled).with("package", dependency.key.as_str()),
        )
        .resolve(Message::new(Id::RunInstall)));
    };
    let used = paks::Used {
        name: id.name.clone(),
        version: id.version.clone(),
        profile: dependency.profile.clone(),
    };
    let folder = root
        .join(INSTALL_FOLDER)
        .join(paks::folder(&id.name, &id.version).as_str());
    let files = installed::read(&folder).map_err(|error| error.failure(root))?;
    let mut package = Package::from_files(files).map_err(|_| installed::damaged(&used))?;
    if matches!(id.version, pak_core::lock::Version::Commit(_)) {
        package.version = id.version.clone();
    }
    if package.id() != *id {
        return Err(installed::damaged(&used));
    }
    let mut read = read_build(manifest, dependency, source, package)?;
    if let Some(cksum) = record.cksum() {
        read.package.cksum = cksum.clone();
    }
    read.installed = record.installed().cloned();
    Ok(read)
}

fn read_build(
    manifest: &Manifest,
    dependency: &Dependency,
    source: Location,
    package: Package,
) -> Result<Read, Failure> {
    let archive: Vec<&ArchivePath> = package.files.iter().map(|file| &file.path).collect();
    let build = pack::build(
        &package.manifest,
        dependency.profile.as_deref(),
        manifest,
        &archive,
    )
    .map_err(|error| {
        let failure = Failure::new(error.to_message());
        match error.resolve(&dependency.key) {
            Some(step) => failure.resolve(step),
            None => failure,
        }
    })?;
    let package = match source {
        Location::Folder(_) => package.copied(&build),
        Location::File(_) | Location::Github { .. } => package,
    };
    let installed = paks::installed_cksum(&package, &build);
    Ok(Read {
        key: dependency.key.clone(),
        source,
        profile: dependency.profile.clone(),
        package,
        build,
        installed,
        warnings: Vec::new(),
    })
}

/// Points the package's link at its first header folder, or removes it when it has none.
fn set_link(paks: &Path, read: &Read) -> Result<(), Failure> {
    let path = paks.join(paks::link(&read.package.name).as_str());
    let Some(first) = read.build.headers.first() else {
        return unlink(&path);
    };
    let target = paks::link_target(&read.package.name, &read.package.version, &first.folder);
    if installed::link_target(&path).as_deref() == Some(Path::new(&target)) {
        return Ok(());
    }
    save::reported(&shown(&path, paks), save::link(&path, &target))
}

fn unlink(path: &Path) -> Result<(), Failure> {
    save::remove_link(path).map_err(|error| {
        let paks = path
            .ancestors()
            .find(|above| above.ends_with(INSTALL_FOLDER))
            .unwrap_or(path);
        cant_remove(shown(path, paks), &error)
    })
}

fn write_includes(root: &Path, paks: &Path, read: &[&Read]) -> Result<Vec<Message>, Failure> {
    let linked: Vec<_> = read
        .iter()
        .map(|read| Installed {
            name: &read.package.name,
            version: &read.package.version,
            manifest: &read.package.manifest,
            build: &read.build,
        })
        .collect();
    let view = paks::include_view(&linked);
    let folder = paks.join(SHORT_FOLDER);
    save::whole_folder(&folder, |partial| {
        save::fill(
            partial,
            view.entries
                .iter()
                .map(|(path, entry)| (path.as_str(), entry)),
            |path, entry| match entry {
                IncludeEntry::Link(target) => save::make_file_link(target, path),
                IncludeEntry::Stub(stub) => save::create_read_only(path, stub.as_bytes()),
            },
        )
    })
    .map_err(|error| installed::Error::saving(&folder, error).failure(root))?;
    Ok(view.warnings)
}

/// `path` as the person knows it, from the project folder.
fn shown(path: &Path, paks: &Path) -> String {
    path.strip_prefix(paks.parent().unwrap_or(paks))
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn cant_read(file: String, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", file)
            .with("reason", io_reason(error.kind())),
    )
}

/// `pak install @manybyte/libnes@0.2` for a missing path dependency keyed by its package name,
/// with the version only when `.pak.json` gives one a person would type: none for a range.
fn install_again(key: &str, version: Option<&semver::VersionReq>) -> Option<Message> {
    // `0.2` and `0.2.1` read as one `^` comparator; anything else is a range.
    let version = match version.map(|version| version.comparators.as_slice()) {
        Some([only]) if only.op == semver::Op::Caret => {
            format!("@{}", only.to_string().trim_start_matches('^'))
        }
        _ => String::new(),
    };
    key.starts_with('@')
        .then(|| Message::new(Id::InstallPackage).with("package", format!("{key}{version}")))
}

fn cant_remove(file: String, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRemove)
            .with("file", file)
            .with("reason", io_reason(error.kind())),
    )
}
