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

//! Choosing what goes into a `.pak`: which project files are packed and where each lands in the
//! archive.

mod archive;
mod build;
mod error;
mod exclude;
mod layout;
mod project;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::fsname::{has_git_name, has_windows_device};
use crate::init;
use crate::manifest::{
    self, Entry, File, FilePath, GITHUB_SOURCE, GithubRepo, Manifest, PackageName, Source, tidy,
};
use crate::message::{Id, Message, ToMessage};
use crate::problems::{Failure, Problems};

pub use archive::{Archive, ArchivePath, Cksum, SharedPath, WriteError, cksum, write};
pub use build::{Build, HeaderFolder, INCLUDE_KIND, ProfileError, build, profile_entries};
pub use error::{Error, Listed, Missing, Placement, Problem};
pub(crate) use layout::Layout;
pub use project::{
    cant_build, choose_project, entry, packable, packed, partial_name, release_file, written_files,
};

use exclude::Patterns;

/// The standard folders. A project grows into them, so one listed in `files` before it exists
/// is skipped rather than missing.
const STANDARD_FOLDERS: [&str; 6] = ["include", "inc", "lib", "src", "assets", "docs"];

/// The standard files, which stay missing when listed and absent.
const STANDARD_FILES: [&str; 2] = ["README.md", "LICENSE"];

/// The standard layout: the standard folders, then the standard files.
pub(crate) fn standard_layout() -> impl Iterator<Item = &'static str> {
    STANDARD_FOLDERS.into_iter().chain(STANDARD_FILES)
}

/// One file or symbolic link in the project, from a listing the host made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    /// Where it is, relative to the project root.
    pub path: ArchivePath,
    /// What it is.
    pub kind: EntryKind,
}

/// What a project entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A symbolic link, which is never followed.
    Link,
    /// Anything else, such as a pipe or a device, which is never read.
    Special,
}

/// A file to pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// Where it is in the project.
    pub source: ArchivePath,
    /// Where it goes in the archive.
    pub archive_path: ArchivePath,
}

/// Chooses the files a `.pak` holds, sorted by archive path, from the manifest and a listing of
/// the project.
///
/// `files` and every profile are the packing list; with no `files`, the standard folders the
/// project has are packed. `.pak.json` is always packed.
///
/// # Errors
///
/// Returns every problem found: listed files that are missing, files that would land on one
/// archive path, a file at a path that is also a folder, archive paths that differ only by
/// case or by how an accented letter is written, archive paths with a name Windows keeps for
/// a device, and `exclude` patterns that don't parse.
///
/// # Panics
///
/// Only on a bug in pak: every archive path is built from paths already checked.
pub fn choose(manifest: &Manifest, project: &[ProjectEntry]) -> Result<Vec<Packed>, Error> {
    let (selection, mut problems, names) = chosen(manifest, project);
    problems.extend(names);
    Problems::unless_empty(problems)?;
    Ok(selection)
}

/// Chooses the files as [`choose`] does, but packs names that clash on macOS or Windows, or
/// that Windows keeps for devices, and returns each such problem as a warning: `pak it
/// --allow-fsnames`, for a project that already uses them where they work.
///
/// # Errors
///
/// Returns every other problem [`choose`] finds.
///
/// # Panics
///
/// Only on a bug in pak: every archive path is built from paths already checked.
pub fn choose_allowing_names(
    manifest: &Manifest,
    project: &[ProjectEntry],
) -> Result<(Vec<Packed>, Vec<Problem>), Error> {
    let (selection, problems, names) = chosen(manifest, project);
    Problems::unless_empty(problems)?;
    Ok((selection, names))
}

/// The files chosen, every problem but the names, and the problems with names that clash on
/// macOS or Windows or that Windows keeps for devices.
fn chosen(
    manifest: &Manifest,
    project: &[ProjectEntry],
) -> (Vec<Packed>, Vec<Problem>, Vec<Problem>) {
    let (patterns, mut problems) = manifest_rules(manifest);
    let manifest_path =
        ArchivePath::parse(manifest::FILE_NAME).expect("the manifest's name is a tidy path");

    let mut targets: BTreeMap<ArchivePath, Vec<Placement>> = BTreeMap::new();
    targets.insert(
        manifest_path.clone(),
        vec![Placement {
            source: manifest_path,
            is_moved: false,
        }],
    );
    let mut missing = Vec::new();

    for (listing, listed) in listings(manifest, project) {
        let found: Vec<&ProjectEntry> = project
            .iter()
            .filter(|entry| listing.covers(entry.path.as_str()))
            .collect();
        if found.is_empty() {
            // A host lists nothing where nothing ships, and a standard folder can come later.
            let can_be_absent = never_ships(&listing.path)
                || (listing.is_standard_folder() && listed == Listed::Files);
            if !can_be_absent {
                missing.push(Missing {
                    path: listing.listed,
                    listed,
                });
            }
            continue;
        }
        for entry in found {
            let path = entry.path.as_str();
            if path == manifest::FILE_NAME {
                continue;
            }
            let target = listing.target(path);
            // `to` can't smuggle a file into a place that never ships.
            if !ships(path, entry.kind, &patterns) || never_ships(&target) {
                continue;
            }
            let target =
                ArchivePath::parse(&target).expect("built from tidy project paths and a tidy `to`");
            let sources = targets.entry(target).or_default();
            if !sources.iter().any(|placed| placed.source == entry.path) {
                sources.push(Placement {
                    source: entry.path.clone(),
                    is_moved: listing.to.is_some(),
                });
            }
        }
    }

    missing.sort();
    missing.dedup();
    problems.extend(missing.into_iter().map(Problem::Missing));
    problems.extend(same_place(&targets));
    let (clashes, files_and_folders) = layout(&targets);
    problems.extend(files_and_folders);
    let mut names = clashes;
    names.extend(devices(&targets));

    let selection = targets
        .into_iter()
        .filter_map(|(archive_path, mut sources)| {
            Some(Packed {
                source: sources.pop()?.source,
                archive_path,
            })
        })
        .collect();
    (selection, problems, names)
}

/// Checks what the manifest alone decides, so a build isn't run for a package that can't pack.
///
/// # Errors
///
/// Returns every `exclude` pattern that doesn't parse.
pub fn check(manifest: &Manifest) -> Result<(), Error> {
    Problems::unless_empty(manifest_rules(manifest).1)
}

/// How `error` reads: missing files grouped under one heading, and the next step each kind of
/// problem brings.
#[must_use]
pub fn failure(error: &Error) -> Failure {
    let mut errors = Vec::new();
    let mut missing = Vec::new();
    let mut resolve = None;
    for problem in error.problems() {
        match problem {
            Problem::Missing(file) => missing.push(file.to_message()),
            Problem::FileDependency { .. } => {
                resolve = Some(Id::ReleaseOrAllowLocal);
                errors.push(problem.to_message());
            }
            Problem::CaseClash { .. } | Problem::Device { .. } => {
                resolve = Some(Id::RenameOrAllow);
                errors.push(problem.to_message());
            }
            other => errors.push(other.to_message()),
        }
    }
    if !missing.is_empty() {
        let heading = Message::new(Id::FilesMissing).with("count", missing.len());
        errors.push(missing.into_iter().fold(heading, Message::detail));
        resolve = Some(Id::BuildOrPrepack);
    }
    Failure {
        errors,
        resolve: resolve.map(Message::new),
    }
}

/// Names each dependency on a `.pak` file, which nobody installing the package has.
///
/// Packing one anyway is the author's call, for a team whose members all have the file.
///
/// # Errors
///
/// Returns every dependency on a `.pak` file.
pub fn local_files(manifest: &Manifest) -> Result<(), Error> {
    let package = manifest
        .name
        .as_ref()
        .map_or("this package", PackageName::name);
    Problems::unless_empty(
        manifest
            .dependencies
            .iter()
            .filter_map(|dependency| match &dependency.source {
                Source::File { path } => Some(Problem::FileDependency {
                    package: package.to_owned(),
                    path: path.clone(),
                }),
                _ => None,
            })
            .collect(),
    )
}

/// A release to depend on in place of a `.pak` file holding `name` at `version`: the GitHub
/// repository named as the package is, at the version's minor series, as in
/// `github:manybyte/libnes@0.2`.
///
/// # Panics
///
/// Never: each part of a package name is a plain repository part.
#[must_use]
pub fn release_instead(name: &PackageName, version: &semver::Version) -> String {
    let repo = GithubRepo::parse(&format!("{}/{}", name.owner(), name.name()))
        .expect("each part of a package name is a plain repository part");
    format!("{GITHUB_SOURCE}{repo}@{}.{}", version.major, version.minor)
}

/// The name `pak it` gives the archive, `<name>.pak`.
#[must_use]
pub fn file_name(name: &PackageName) -> String {
    format!("{}.pak", name.name())
}

/// What the packing list can reach, for a host deciding which parts of the project to list.
pub struct PackingList(Vec<(Listing, Listed)>);

impl PackingList {
    /// The packing list `manifest` sets out.
    #[must_use]
    pub fn new(manifest: &Manifest) -> Self {
        Self(packing_list(manifest))
    }

    /// Whether the host should list `path`: it is, holds, or sits inside something the packing
    /// list names, and isn't somewhere that never ships. Listing only these leaves `.git/` and
    /// build scratch unread.
    #[must_use]
    pub fn wants(&self, path: &str) -> bool {
        path == manifest::FILE_NAME
            || (!never_ships(path)
                && self
                    .0
                    .iter()
                    .any(|(listing, _)| listing.covers(path) || is_inside(&listing.path, path)))
    }
}

/// The `exclude` patterns, and each one that does not parse.
fn manifest_rules(manifest: &Manifest) -> (Patterns, Vec<Problem>) {
    let mut problems = Vec::new();
    let patterns = Patterns::new(&manifest.exclude).unwrap_or_else(|errors| {
        problems.extend(errors);
        Patterns::default()
    });
    (patterns, problems)
}

/// One `files` or profile entry, with its path and `to` made tidy.
struct Listing {
    /// The path as written.
    listed: FilePath,
    path: String,
    to: Option<String>,
}

impl Listing {
    fn new(file: &File) -> Self {
        Self {
            listed: file.path.clone(),
            path: tidy(file.path.as_str()).to_owned(),
            to: file.to.as_ref().map(|to| tidy(to.as_str()).to_owned()),
        }
    }

    fn standard(path: &str) -> Self {
        Self {
            listed: FilePath::parse(path).expect("the standard names are paths"),
            path: path.to_owned(),
            to: None,
        }
    }

    /// A standard folder, at its own place in the archive.
    fn is_standard_folder(&self) -> bool {
        self.to.is_none() && STANDARD_FOLDERS.contains(&self.path.as_str())
    }

    /// Whether the project path is this file, or a file in this folder.
    fn covers(&self, path: &str) -> bool {
        self.path.is_empty() || path == self.path || is_inside(path, &self.path)
    }

    /// Where a file this listing covers goes in the archive.
    fn target(&self, path: &str) -> String {
        let Some(to) = &self.to else {
            return path.to_owned();
        };
        let rest = path.strip_prefix(&self.path).unwrap_or(path);
        let rest = rest.trim_start_matches('/');
        match (to.is_empty(), rest.is_empty()) {
            // `"to": "./"` on a file puts it at the archive root.
            (true, true) => path.rsplit('/').next().unwrap_or(path).to_owned(),
            (false, true) => to.clone(),
            (true, false) => rest.to_owned(),
            (false, false) => format!("{to}/{rest}"),
        }
    }
}

/// Every entry of the packing list the project has, with where it was listed; with no `files`,
/// a standard folder or file the project lacks isn't listed at all.
fn listings(manifest: &Manifest, project: &[ProjectEntry]) -> Vec<(Listing, Listed)> {
    let mut listings = packing_list(manifest);
    if manifest.files.is_none() {
        listings.retain(|(listing, listed)| {
            *listed != Listed::Files
                || project
                    .iter()
                    .any(|entry| listing.covers(entry.path.as_str()))
        });
    }
    listings
}

/// Every entry of the packing list, with where it was listed: `files`, or the standard folders
/// and files when there is none, then each profile.
fn packing_list(manifest: &Manifest) -> Vec<(Listing, Listed)> {
    let mut listings = Vec::new();
    match &manifest.files {
        Some(entries) => {
            for file in entries.iter().flat_map(files_of) {
                listings.push((Listing::new(file), Listed::Files));
            }
        }
        None => {
            for path in standard_layout() {
                listings.push((Listing::standard(path), Listed::Files));
            }
        }
    }
    for (name, entries) in &manifest.profiles {
        for file in entries.iter().flat_map(files_of) {
            listings.push((Listing::new(file), Listed::Profile(name.clone())));
        }
    }
    listings
}

/// The files of one entry; every alternative ships, and the consumer's build picks one.
pub(crate) fn files_of(entry: &Entry) -> Vec<&File> {
    match entry {
        Entry::File(file) => vec![file],
        Entry::Alternatives(alternatives) => alternatives.iter().map(|a| &a.file).collect(),
    }
}

/// Whether a listed file ships: a regular file, in no place that never ships, matching no
/// `exclude` pattern.
fn ships(path: &str, kind: EntryKind, patterns: &Patterns) -> bool {
    kind == EntryKind::File && !never_ships(path) && patterns.matching(path).is_none()
}

/// Whether nothing at `path`, in the project or in the archive, may ever ship: installed
/// packages, `.git/`, `.projrc` and credentials.
fn never_ships(path: &str) -> bool {
    let has_folder = |folder: &str| path.split('/').any(|segment| segment == folder);
    let name = path.rsplit('/').next().unwrap_or(path);
    has_folder(init::INSTALL_FOLDER)
        || has_git_name(path)
        || name == ".projrc"
        || is_credentials(name)
}

fn is_credentials(name: &str) -> bool {
    // Case doesn't make a key file safe to ship.
    let name = name.to_ascii_lowercase();
    let extension = std::path::Path::new(&name)
        .extension()
        .and_then(|extension| extension.to_str());
    matches!(
        name.as_str(),
        ".env" | ".npmrc" | ".netrc" | "id_rsa" | "id_ed25519"
    ) || name.starts_with(".env.")
        || matches!(extension, Some("pem" | "key"))
}

/// Whether `path` sits somewhere inside `folder`.
fn is_inside(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn same_place(targets: &BTreeMap<ArchivePath, Vec<Placement>>) -> Vec<Problem> {
    targets
        .iter()
        .filter(|(_, sources)| sources.len() > 1)
        .map(|(archive_path, sources)| {
            let mut sources = sources.clone();
            sources.sort_by(|a, b| a.source.cmp(&b.source));
            Problem::SamePlace {
                archive_path: archive_path.clone(),
                sources,
            }
        })
        .collect()
}

fn devices(targets: &BTreeMap<ArchivePath, Vec<Placement>>) -> Vec<Problem> {
    targets
        .keys()
        .filter(|target| has_windows_device(target.as_str()))
        .map(|path| Problem::Device { path: path.clone() })
        .collect()
}

/// The archive paths that are one file on a system that folds names, and each file at a path
/// another file's folder also takes.
fn layout(targets: &BTreeMap<ArchivePath, Vec<Placement>>) -> (Vec<Problem>, Vec<Problem>) {
    let mut layout = Layout::default();
    for target in targets.keys() {
        layout.add(target, false);
    }
    let clashes = layout
        .case_clashes()
        .into_iter()
        .map(|paths| Problem::CaseClash { paths })
        .collect();
    let files_and_folders = layout
        .files_and_folders()
        .into_iter()
        .map(|path| Problem::FileAndFolder { path })
        .collect();
    (clashes, files_and_folders)
}
