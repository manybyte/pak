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

//! `pak install <pkg>` for a package on this machine: where the argument points, the package read
//! from its `.pak` file or its project folder, the profile picked for each, and the dependencies
//! written to `.pak.json`.

use crate::lock::PackageVersion;
use crate::manifest::{self, DependencyPath, Manifest, PackageName};
use crate::message::{Id, Join, Message, ToMessage, Value};
use crate::pack::{self, Packed, ProfileError, ProjectEntry};
use crate::paks::Location;
use crate::problems::Failure;

use super::{Limits, Package, ReadError, Unpacked, with_dependency};

/// The dependency a person added, before the install reads it into `pak.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// Its key in `.pak.json`.
    pub key: String,
    /// The package's full name.
    pub name: PackageName,
    /// Where it was read from.
    pub location: Location,
    /// The profile picked for it.
    pub profile: Option<String>,
}

/// The path `argument` names a package on this machine at: it starts with `./` or `../`.
///
/// # Errors
///
/// Returns an argument that names no local package, or a path that breaks a rule.
pub fn local_path(argument: &str) -> Result<DependencyPath, Failure> {
    if !argument.starts_with("./") && !argument.starts_with("../") {
        return Err(
            Failure::new(Message::new(Id::LocalOnly).with("source", argument))
                .resolve(Message::new(Id::GivePath)),
        );
    }
    DependencyPath::parse(argument).map_err(|error| Failure::new(error.explain(argument)))
}

/// There is nothing at `path`.
#[must_use]
pub fn not_found(path: &str) -> Failure {
    Failure::new(Message::new(Id::NotFound).with("path", path))
}

/// Why the package at `file` can't be installed, and the fresh copy that fixes it when one does.
#[must_use]
pub fn cant_install(error: &ReadError, file: &str) -> Failure {
    let failure = Failure::new(error.explain(file));
    match error.resolve(file) {
        Some(step) => failure.resolve(step),
        None => failure,
    }
}

/// The package in the `.pak` file `file`, from its bytes, and a warning for each name let through
/// with `allow_names`.
///
/// # Errors
///
/// Returns why the archive can't be installed.
pub fn read_archive(
    bytes: &[u8],
    file: &str,
    allow_names: bool,
) -> Result<(Package, Vec<Message>), Failure> {
    let read = if allow_names {
        Package::read_allowing_names(bytes, &Limits::default())
    } else {
        Package::read(bytes, &Limits::default()).map(|package| (package, Vec::new()))
    };
    let (package, names) = read.map_err(|error| cant_install(&error, file))?;
    Ok((
        package,
        names
            .iter()
            .filter_map(super::Problem::name_warning)
            .collect(),
    ))
}

/// The manifest of the package's project folder at `path`, from its `.pak.json` `text` (`None`
/// when it has none), keeping only `profile` of its profiles: the files `pak it` would pack from
/// its `files` and that profile, never another profile's, so one not built yet doesn't stop the
/// install.
///
/// # Errors
///
/// Returns a folder with no `.pak.json`, or every problem with it.
pub fn folder_manifest(
    path: &DependencyPath,
    text: Option<&str>,
    profile: Option<&str>,
) -> Result<Manifest, Failure> {
    let file = format!("{path}/{}", manifest::FILE_NAME);
    let Some(text) = text else {
        return Err(not_found(&file).resolve(Message::new(Id::PointAtPackage)));
    };
    let mut copied = manifest::parse(text)
        .map_err(|error| manifest::failure(&error, &file))?
        .manifest;
    copied
        .profiles
        .retain(|(name, _)| Some(name.as_str()) == profile);
    Ok(copied)
}

/// The files the folder at `path` gives the install, from `copied`, its [`folder_manifest`], and
/// `entries`, what its packing list reaches, with a warning for each name let through with
/// `allow_names`.
///
/// # Errors
///
/// Returns every problem packing finds, said to be in the folder, with building or fixing them
/// there as the next step.
pub fn folder_files(
    path: &DependencyPath,
    copied: &Manifest,
    entries: &[ProjectEntry],
    allow_names: bool,
) -> Result<(Vec<Packed>, Vec<Message>), Failure> {
    let selected = if allow_names {
        pack::choose_allowing_names(copied, entries)
    } else {
        pack::choose(copied, entries).map(|selection| (selection, Vec::new()))
    };
    let (selection, names) = selected.map_err(|error| {
        let missing = error
            .problems()
            .iter()
            .any(|problem| matches!(problem, pack::Problem::Missing(_)));
        let failure = pack::failure(&error).within(path.as_str());
        if missing {
            failure.resolve(Message::new(Id::BuildIn).with("folder", path.to_string()))
        } else {
            failure.resolve(Message::new(Id::FixIn).with("folder", path.to_string()))
        }
    })?;
    Ok((selection, names.iter().map(ToMessage::to_message).collect()))
}

/// The package in the folder at `path`, from the [`folder_files`] read.
///
/// # Errors
///
/// Returns a folder whose `.pak.json` has no name or version, saying what to add, or why its
/// files don't make a package.
pub fn folder_package(path: &DependencyPath, files: Vec<Unpacked>) -> Result<Package, Failure> {
    Package::from_files(files).map_err(|error| match error {
        // The folder is a project the person can fix, not a download to fetch again.
        ReadError::Unnamed => {
            let file = format!("{path}/{}", manifest::FILE_NAME);
            Failure::new(Message::new(Id::NeedsNameVersion).with("file", file.as_str())).resolve(
                Message::new(Id::AddNameVersion)
                    .with("name", PackageName::like(&folder_name(path)))
                    .with("file", file.as_str()),
            )
        }
        other => cant_install(&other, path.as_str()),
    })
}

/// The `.pak.json` `text` of `project` with each of `named` added, a package read from where its
/// argument points, and what was added, in order, each key once. `profile` goes to each package
/// that has profiles; one with profiles and none given is asked for through `ask`, which answers
/// `None` where nobody can answer, except in a library, which leaves the pick to its users.
///
/// # Errors
///
/// Returns a package that needs a profile nobody picked, what `ask` returns, or every problem with
/// `text`.
pub fn add(
    text: &str,
    project: &Manifest,
    named: &[(Location, &Package, &str)],
    profile: Option<&str>,
    mut ask: impl FnMut(&Message) -> Result<Option<String>, Failure>,
) -> Result<(String, Vec<Added>), Failure> {
    let is_library = project.name.is_some() && project.version.is_some();
    // A profile no named package has still reaches them, so the install names the mistake.
    let any_has_profiles = named
        .iter()
        .any(|(_, package, _)| !package.manifest.profiles.is_empty());
    let mut text = text.to_owned();
    let mut added: Vec<Added> = Vec::new();
    for (source, package, argument) in named {
        let has_profiles = !package.manifest.profiles.is_empty();
        let picked = match profile {
            Some(_) if any_has_profiles && !has_profiles => None,
            Some(profile) => Some(profile.to_owned()),
            None if has_profiles && !is_library => Some(pick_profile(source, package, &mut ask)?),
            None => None,
        };
        pack::profile_entries(&package.manifest, picked.as_deref(), project)
            .map_err(|error| Failure::new(error.to_message()))?;
        let (written, key) = with_dependency(
            &text,
            source,
            package,
            picked.as_deref(),
            argument,
            is_library,
        )
        .map_err(|error| manifest::failure(&error, manifest::FILE_NAME))?;
        text = written;
        added.retain(|earlier| earlier.key != key);
        added.push(Added {
            key,
            name: package.name.clone(),
            location: source.clone(),
            profile: picked,
        });
    }
    Ok((text, added))
}

/// The line saying the dependency `key` was added: the package `id` read from `source`, with the
/// profile `picked`; a branch fallback names the version the package's manifest declares.
///
/// # Panics
///
/// Only on a bug in pak: a package fetched from a branch has a manifest version.
#[must_use]
pub fn added(
    key: &str,
    id: &PackageVersion,
    source: &Location,
    picked: Option<&str>,
    declared_version: Option<&semver::Version>,
) -> Message {
    let profile = picked.map(|profile| Message::new(Id::WithProfile).with("profile", profile));
    match source {
        Location::Github {
            reference,
            is_tag: true,
            ..
        } => added_line(key, id)
            .with("profile", profile)
            .with("source", format!("tag {reference}")),
        Location::Github {
            reference,
            rev,
            fallback: true,
            ..
        } => {
            let version = declared_version.expect("the fetched manifest has a version");
            Message::new(Id::GithubAddedBranch)
                .with("key", Message::new(Id::AddedKey).with("key", key))
                .with("package", id.name.to_string())
                .with("version", version.to_string())
                .with("profile", profile)
                .with("branch", reference.as_str())
                .with("commit", rev.to_string())
        }
        _ => added_line(key, id)
            .with("profile", profile)
            .with("source", source.shown()),
    }
}

fn added_line(key: &str, id: &PackageVersion) -> Message {
    Message::new(Id::Added)
        .with(
            "key",
            (key != id.name.to_string()).then(|| Message::new(Id::AddedKey).with("key", key)),
        )
        .with("package", id.name.to_string())
        .with("version", id.version.to_string())
}

/// The profile `ask` picks for `package`, read from `source`.
fn pick_profile(
    source: &Location,
    package: &Package,
    ask: &mut impl FnMut(&Message) -> Result<Option<String>, Failure>,
) -> Result<String, Failure> {
    let profiles = || package.manifest.profiles.iter().map(|(name, _)| name);
    let question = Message::new(Id::WhichProfile)
        .with("package", package.name.name())
        .with(
            "profiles",
            Value::list(profiles().map(String::as_str), Join::Comma),
        );
    match ask(&question)? {
        Some(answer) if !answer.is_empty() => Ok(answer),
        _ => {
            let needed = ProfileError::Needed {
                package: package.name.name().to_owned(),
                profiles: profiles().cloned().collect(),
            };
            Err(Failure::new(needed.to_message()).resolve(
                Message::new(Id::InstallProfile)
                    .with("path", source_argument(source))
                    .with("profile", "<profile>"),
            ))
        }
    }
}

/// The source spelling accepted by `pak install` for selecting a profile.
fn source_argument(source: &Location) -> String {
    match source {
        Location::Github { repo, .. } => format!("github:{repo}"),
        _ => source.shown(),
    }
}

/// The last part of `path`, the folder's own name.
fn folder_name(path: &DependencyPath) -> String {
    path.as_str()
        .rsplit('/')
        .find(|part| !part.is_empty() && *part != "..")
        .unwrap_or_default()
        .to_owned()
}
