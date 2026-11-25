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

//! What one build of a package gets from its `.pak`: the files its `files` and the picked
//! profile name, worked out from the package's own `.pak.json`, each with its kind, and its
//! header folders.

#[cfg(test)]
mod tests;

use super::{ArchivePath, Listing, STANDARD_FOLDERS, standard_layout};
use crate::manifest::{self, Compatibility, Entry, File, Manifest, same_names, tidy};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};
use crate::shown::Shown;

/// The kind of headers, which a header folder of another name declares.
pub const INCLUDE_KIND: &str = "include";

/// The kinds pak knows by a file's ending, spec → Kinds; a package's `kinds` come first.
const KINDS: [(&str, &[&str]); 4] = [
    ("lib", &[".lib", ".a"]),
    ("cfg", &[".cfg"]),
    ("dbg", &[".dbg"]),
    (INCLUDE_KIND, &[".h", ".inc"]),
];

/// What one build of a package gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// Each file the build gets, `.pak.json` included, in path order.
    pub files: Vec<ArchivePath>,
    /// Each header folder it has, in the order its `files` lists them, so the first is the one
    /// its link reaches.
    pub headers: Vec<HeaderFolder>,
    /// Each file but `.pak.json`, with its kind when it has one: `files` first, then the
    /// profile's, in the order they list them, a folder's files in path order.
    pub listed: Vec<(ArchivePath, Option<String>)>,
    /// Sub-lists with no matching alternative, which `pak check` warns about.
    pub warnings: Vec<Message>,
}

impl Build {
    /// The build's files of any of `kinds`, in [`Build::listed`] order.
    pub fn of_kind<'a>(&'a self, kinds: &'a [&str]) -> impl Iterator<Item = &'a ArchivePath> {
        self.listed
            .iter()
            .filter(move |(_, of)| of.as_deref().is_some_and(|of| kinds.contains(&of)))
            .map(|(path, _)| path)
    }
}

/// A header folder of a build, and each file of the build in it, by its path from the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderFolder {
    pub folder: ArchivePath,
    pub files: Vec<ArchivePath>,
}

/// Why a build can't be worked out: the profile the project picked doesn't fit the package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// The package has profiles and the project picked none.
    Needed {
        /// The package, without its owner.
        package: String,
        /// Its profiles.
        profiles: Vec<String>,
    },
    /// The project picked a profile the package doesn't have.
    Unknown {
        /// The package, without its owner.
        package: String,
        /// The profile picked.
        profile: String,
        /// Its profiles; empty when it has none.
        profiles: Vec<String>,
    },
}

impl ToMessage for ProfileError {
    fn to_message(&self) -> Message {
        match self {
            Self::Needed { package, profiles } => Message::new(Id::NeedsProfile)
                .with("package", package.as_str())
                .with(
                    "profiles",
                    Value::list(profiles.iter().map(String::as_str), Join::Comma),
                ),
            Self::Unknown {
                package,
                profile,
                profiles,
            } if profiles.is_empty() => Message::new(Id::NoProfiles)
                .with("package", package.as_str())
                .with("profile", profile.as_str()),
            Self::Unknown {
                package,
                profile,
                profiles,
            } => Message::new(Id::NoProfile)
                .with("package", package.as_str())
                .with("profile", profile.as_str())
                .with(
                    "profiles",
                    Value::list(profiles.iter().map(String::as_str), Join::And),
                ),
        }
    }
}

impl ProfileError {
    /// The next step for the dependency `key`: picking a profile, when the package needs one.
    #[must_use]
    pub fn resolve(&self, key: &str) -> Option<Message> {
        match self {
            Self::Needed { .. } => Some(Message::new(Id::AddProfile).with("key", key)),
            Self::Unknown { .. } => None,
        }
    }
}

display_as_message!(ProfileError);

impl std::error::Error for ProfileError {}

/// The entries of the profile picked from the package `manifest` describes, for the project whose
/// manifest is `project`: none when it picks none and the package has none or the project is a
/// library, which leaves the pick to its users.
///
/// # Errors
///
/// Returns the profile problem when the package has profiles and none is picked, or the one
/// picked isn't the package's.
pub fn profile_entries<'a>(
    manifest: &'a Manifest,
    profile: Option<&str>,
    project: &Manifest,
) -> Result<&'a [Entry], ProfileError> {
    let package = || package_shown(manifest).to_owned();
    let profiles = || -> Vec<String> {
        manifest
            .profiles
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    };
    match profile {
        None if manifest.profiles.is_empty()
            || (project.name.is_some() && project.version.is_some()) =>
        {
            Ok(&[])
        }
        None => Err(ProfileError::Needed {
            package: package(),
            profiles: profiles(),
        }),
        Some(picked) => match manifest.profiles.iter().find(|(name, _)| name == picked) {
            Some((_, entries)) => Ok(entries.as_slice()),
            None => Err(ProfileError::Unknown {
                package: package(),
                profile: picked.to_owned(),
                profiles: profiles(),
            }),
        },
    }
}

/// The build of the package `manifest` describes, with `profile` picked, for the project whose
/// manifest is `project`, from the files of its `.pak`: `.pak.json`, each file its `files`
/// covers, or the standard folders when it has none, and each the profile covers. Of each
/// sub-list of alternatives, only the first whose `"for"` the project's `compatibility` matches,
/// through its `glossary`, is taken.
///
/// # Errors
///
/// Returns the profile problem when the package has profiles and none is picked, or the one
/// picked isn't the package's.
///
/// # Panics
///
/// Never: a header folder and a path under it are plain paths, and so is the rest of one.
pub fn build(
    manifest: &Manifest,
    profile: Option<&str>,
    project: &Manifest,
    archive: &[&ArchivePath],
) -> Result<Build, ProfileError> {
    let profile_entries = profile_entries(manifest, profile, project)?;
    let mut listings: Vec<(Listing, Option<&String>)> = match &manifest.files {
        Some(entries) => taken(entries, project).flatten().map(archived).collect(),
        None => standard_layout()
            .map(|path| (Listing::standard(path), None))
            .collect(),
    };
    listings.extend(taken(profile_entries, project).flatten().map(archived));
    let mut files: Vec<ArchivePath> = archive
        .iter()
        .filter(|path| {
            path.as_str() == manifest::FILE_NAME
                || listings
                    .iter()
                    .any(|(listing, _)| listing.covers(path.as_str()))
        })
        .map(|path| (*path).clone())
        .collect();
    files.sort();
    let mut listed: Vec<(ArchivePath, Option<String>)> = Vec::new();
    for (listing, declared) in &listings {
        for path in &files {
            if path.as_str() != manifest::FILE_NAME
                && listing.covers(path.as_str())
                && !listed.iter().any(|(seen, _)| seen == path)
            {
                let kind = declared
                    .cloned()
                    .or_else(|| kind_by_ending(manifest, path.as_str()));
                listed.push((path.clone(), kind));
            }
        }
    }
    let headers = header_folders(manifest)
        .into_iter()
        .filter_map(|folder| {
            let inside: Vec<ArchivePath> = files
                .iter()
                .filter_map(|file| file.as_str().strip_prefix(&format!("{folder}/")))
                .map(|rest| ArchivePath::parse(rest).expect("the rest of a plain path is one"))
                .collect();
            let folder = ArchivePath::parse(&folder).ok()?;
            (!inside.is_empty()).then_some(HeaderFolder {
                folder,
                files: inside,
            })
        })
        .collect();
    let warnings = unmatched(
        package_shown(manifest),
        manifest.files.as_deref().unwrap_or_default(),
        profile_entries,
        profile,
        project,
    );
    Ok(Build {
        files,
        headers,
        listed,
        warnings,
    })
}

/// The package `manifest` describes, without its owner, as messages name it.
fn package_shown(manifest: &Manifest) -> &str {
    manifest
        .name
        .as_ref()
        .map_or("the package", |name| name.name())
}

/// A warning for each sub-list in `files` or the picked profile where no alternative matches
/// `project`.
fn unmatched(
    package: &str,
    files: &[Entry],
    profile_entries: &[Entry],
    profile: Option<&str>,
    project: &Manifest,
) -> Vec<Message> {
    let mut warnings = Vec::new();
    let places = [
        (files, Message::new(Id::PlaceKey).with("key", "files")),
        (
            profile_entries,
            Message::new(Id::PlaceProfile).with("key", Shown(profile.unwrap_or_default())),
        ),
    ];
    for (entries, place) in places {
        for (index, file) in taken(entries, project).enumerate() {
            if file.is_none() {
                warnings.push(
                    Message::new(Id::NoAlternative)
                        .with("package", Shown(package))
                        .with(
                            "place",
                            Message::new(Id::PlaceItem)
                                .with("number", index + 1)
                                .with("outer", place.clone()),
                        ),
                );
            }
        }
    }
    warnings
}

/// The kind `path`'s ending gives it: the package's own `kinds` first, then the ones pak knows.
fn kind_by_ending(manifest: &Manifest, path: &str) -> Option<String> {
    let path = path.to_ascii_lowercase();
    let own = manifest
        .kinds
        .iter()
        .map(|(kind, endings)| (kind.as_str(), endings.iter().map(String::as_str).collect()));
    let known = KINDS
        .iter()
        .map(|(kind, endings)| (*kind, endings.to_vec()));
    own.chain(known)
        .find(|(_, endings): &(&str, Vec<&str>)| {
            endings
                .iter()
                .any(|ending| path.ends_with(&ending.to_ascii_lowercase()))
        })
        .map(|(kind, _)| kind.to_owned())
}

/// The files of `entries` a build takes: each plain one, and of each sub-list the first
/// alternative whose `"for"` the project matches.
fn taken<'a>(
    entries: &'a [Entry],
    project: &'a Manifest,
) -> impl Iterator<Item = Option<&'a File>> {
    entries.iter().map(move |entry| match entry {
        Entry::File(file) => Some(file),
        Entry::Alternatives(alternatives) => alternatives
            .iter()
            .find(|alternative| {
                alternative
                    .target
                    .as_ref()
                    .is_none_or(|target| matches(target, project))
            })
            .map(|alternative| &alternative.file),
    })
}

/// A listing at the place `file` took in the archive, with the kind `file` declares.
fn archived(file: &File) -> (Listing, Option<&String>) {
    let mut listing = Listing::new(file);
    if let Some(to) = listing.to.take() {
        listing.path = to;
    }
    (listing, file.kind.as_ref())
}

/// Whether the project's `compatibility` has `target`'s name, or one its `glossary` says means
/// the same, at or above its minimum version.
fn matches(target: &Compatibility, project: &Manifest) -> bool {
    let names = same_names(&project.glossary, &target.name);
    project.compatibility.iter().flatten().any(|entry| {
        names.contains(&entry.name.as_str())
            && match (&target.version, &entry.version) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(minimum), Some(version)) => numbers(version) >= numbers(minimum),
            }
    })
}

/// A dotted version's numbers, for comparing; a part that isn't a number counts as 0.
fn numbers(version: &str) -> Vec<u64> {
    let mut numbers: Vec<u64> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    numbers
}

/// The header folders `files` lists, in its order: `include`, `inc`, or a folder of kind
/// `include`; with no `files`, the standard ones.
fn header_folders(manifest: &Manifest) -> Vec<String> {
    let is_standard_header = |path: &str| matches!(path, "include" | "inc");
    let mut folders: Vec<String> = match &manifest.files {
        None => STANDARD_FOLDERS
            .into_iter()
            .filter(|folder| is_standard_header(folder))
            .map(str::to_owned)
            .collect(),
        Some(entries) => entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::File(file) => Some(file),
                Entry::Alternatives(_) => None,
            })
            .filter_map(|file| {
                let path = tidy(file.to.as_ref().unwrap_or(&file.path).as_str());
                let is_header = match &file.kind {
                    Some(kind) => kind == INCLUDE_KIND,
                    None => is_standard_header(path),
                };
                (is_header && !path.is_empty()).then(|| path.to_owned())
            })
            .collect(),
    };
    let mut seen = Vec::new();
    folders.retain(|folder| {
        let first = !seen.contains(folder);
        seen.push(folder.clone());
        first
    });
    folders
}
