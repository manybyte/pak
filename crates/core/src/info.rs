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

//! Package metadata and the source version to inspect, without installing anything.

#[cfg(test)]
mod tests;

use crate::lock::{Lock, NonEmpty, PackageVersion, Version};
use crate::manifest::{Entry, File, GitPin, GithubRepo, Manifest};
use crate::message::{Id, Join, Message, Value};
use crate::outdated::{Error, Problem};
use crate::pack;
use crate::paks::Location;
use crate::resolve::{self, Chain, Origin};
use crate::shown::Shown;
use crate::tags::{self, Choice, Refs};

/// Reports metadata and declared files, including every profile without choosing a build.
#[must_use]
pub fn report(manifest: &Manifest, versions: &[Version]) -> Vec<Message> {
    let mut versions = versions.to_vec();
    versions.sort();
    versions.dedup();
    let files = manifest.files.as_ref().map_or_else(
        || list(pack::standard_layout().map(Value::from)),
        |entries| declared_files(entries),
    );
    let mut lines = vec![
        Message::new(Id::Inspected)
            .with(
                "package",
                manifest
                    .name
                    .as_ref()
                    .map_or_else(unspecified, |name| name.to_string().into()),
            )
            .with(
                "version",
                manifest
                    .version
                    .as_ref()
                    .map_or_else(unspecified, |version| version.to_string().into()),
            ),
        Message::new(Id::InfoVersions)
            .with("versions", list(versions.iter().map(ToString::to_string))),
        Message::new(Id::InfoTags).with("tags", list(manifest.tags.iter().map(|tag| Shown(tag)))),
        Message::new(Id::InfoLicense).with(
            "license",
            manifest
                .license
                .as_ref()
                .map_or_else(unspecified, |license| Shown(license.as_str()).into()),
        ),
        Message::new(Id::InfoProfiles).with(
            "profiles",
            list(manifest.profiles.iter().map(|(name, _)| Shown(name))),
        ),
        Message::new(Id::InfoFiles).with("files", files),
    ];
    lines.extend(manifest.profiles.iter().map(|(profile, entries)| {
        Message::new(Id::InfoProfileFiles)
            .with("profile", Shown(profile))
            .with("files", declared_files(entries))
    }));
    lines
}

fn unspecified() -> Value {
    Message::new(Id::NotSpecified).into()
}

fn list<T: Into<Value>>(items: impl IntoIterator<Item = T>) -> Value {
    let items: Vec<Value> = items.into_iter().map(Into::into).collect();
    if items.is_empty() {
        Message::new(Id::InfoNone).into()
    } else {
        Value::List(items, Join::Comma)
    }
}

fn declared_files(entries: &[Entry]) -> Value {
    list(entries.iter().flat_map(pack::files_of).map(file_message))
}

fn file_message(file: &File) -> Message {
    match &file.to {
        Some(target) => Message::new(Id::PlacedMoved)
            .with("path", Shown(file.path.as_str()))
            .with("target", Shown(target.as_str())),
        None => Message::new(Id::Placed).with("path", Shown(file.path.as_str())),
    }
}

/// Selects the newest allowed version tag or the exact pinned revision to inspect.
///
/// # Errors
///
/// Returns the existing version or revision problem when no selection is possible.
pub fn github(repo: &GithubRepo, refs: &Refs, pin: Option<&GitPin>) -> Result<Location, Error> {
    let choice = tags::choose(repo, refs, pin).map_err(|error| {
        Error::new(
            error
                .problems()
                .iter()
                .cloned()
                .map(Problem::Revision)
                .collect(),
        )
    })?;
    let (reference, commit, is_tag, fallback) = match choice {
        Choice::Versions(tags) => {
            let requirement = match pin {
                Some(GitPin::Requirement(requirement)) => requirement.clone(),
                _ => semver::VersionReq::STAR,
            };
            let tag = tags
                .iter()
                .filter(|tag| requirement.matches(&tag.version))
                .max_by(|left, right| {
                    left.version
                        .cmp(&right.version)
                        .then_with(|| right.name.cmp(&left.name))
                })
                .ok_or_else(|| {
                    Error::from(Problem::Version(resolve::Problem::no_match(
                        Origin::Github(repo.clone()),
                        Chain {
                            packages: Vec::new(),
                            requirement: requirement.clone(),
                        },
                        tags.iter().map(|tag| tag.version.clone()).collect(),
                    )))
                })?;
            (tag.name.clone(), tag.commit.clone(), true, false)
        }
        Choice::DefaultBranch { branch, commit } => (branch, commit, false, true),
        Choice::Rev { reference, commit } => (reference, commit, false, false),
    };
    Ok(Location::Github {
        repo: repo.clone(),
        rev: NonEmpty::new(&commit).ok_or_else(|| {
            Problem::Revision(tags::Problem::UnknownRev {
                repo: repo.clone(),
                revision: reference.clone(),
            })
        })?,
        reference,
        is_tag,
        fallback,
    })
}

/// Finds an installed alias's copy or every installed version of a full package name.
///
/// # Errors
///
/// Returns a missing installation when the lockfile has no matching package.
pub fn installed<'a>(lock: &'a Lock, package: &str) -> Result<Vec<&'a PackageVersion>, Error> {
    let found = NonEmpty::new(package)
        .and_then(|alias| lock.aliases().get(&alias))
        .map_or_else(
            || {
                lock.packages()
                    .keys()
                    .filter(|id| id.name.to_string() == package)
                    .collect()
            },
            |id| vec![id],
        );
    if found.is_empty() {
        Err(Problem::NotInstalled(package.to_owned()).into())
    } else {
        Ok(found)
    }
}
