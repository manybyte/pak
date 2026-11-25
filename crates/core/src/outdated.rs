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

//! Newer releases, revision pins and local rebuilds of the project's direct dependencies.

use semver::VersionReq;

use crate::install::Package;
use crate::lock::{Lock, Locked, PackageVersion, Version};
use crate::manifest::{Dependency, GitPin, GithubRepo, Manifest, PackageName, Source};
use crate::message::{Id, Message, ToMessage, display_as_message};
use crate::pack::{self, ProfileError};
use crate::resolve::{self, Chain, Origin};
use crate::shown::Shown;
use crate::tags::{self, Choice, Refs};

/// Why a dependency's available versions could not be reported.
pub type Error = crate::problems::Problems<Problem>;

/// A missing installation, unavailable version or unreadable local build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The dependency has no installed copy from its declared source.
    NotInstalled(String),
    /// No advertised version meets its requirement.
    Version(resolve::Problem),
    /// Its revision pin cannot be resolved.
    Revision(tags::Problem),
    /// Its local source now holds another package.
    Name {
        /// The local source path.
        path: String,
        /// The package found there.
        found: PackageName,
        /// The installed package.
        wanted: PackageName,
    },
    /// The picked profile cannot be built.
    Profile {
        /// The dependency key.
        key: String,
        /// What prevents the build.
        error: ProfileError,
    },
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::NotInstalled(key) => Message::new(Id::NotInstalled).with("package", Shown(key)),
            Self::Version(problem) => problem.to_message(),
            Self::Revision(problem) => problem.to_message(),
            Self::Name {
                path,
                found,
                wanted,
            } => Message::new(Id::HoldsOther)
                .with("path", Shown(path))
                .with("found", found.to_string())
                .with("wanted", wanted.to_string()),
            Self::Profile { error, .. } => error.to_message(),
        }
    }
}

display_as_message!(Problem);

impl Problem {
    /// The next step when there is one.
    #[must_use]
    pub fn resolve(&self) -> Option<Message> {
        match self {
            Self::Version(problem) => problem.resolve(),
            Self::Profile {
                key,
                error: ProfileError::Needed { .. },
            } => Some(Message::new(Id::AddProfile).with("key", Shown(key))),
            Self::NotInstalled(_) | Self::Name { .. } | Self::Revision(_) => {
                Some(Message::new(Id::RunInstall))
            }
            Self::Profile { .. } => None,
        }
    }
}

/// Looks up the dependency's locked copy, refusing records from a different source.
///
/// # Errors
///
/// Returns the dependency key when it needs installing first.
pub fn installed<'a>(
    dependency: &Dependency,
    lock: &'a Lock,
) -> Result<(&'a PackageVersion, &'a Locked), Error> {
    let missing = || Error::from(Problem::NotInstalled(dependency.key.clone()));
    let id = lock.dependency(&dependency.key).ok_or_else(missing)?;
    let record = lock.packages().get(id).ok_or_else(missing)?;
    let same_source = match (&dependency.source, record) {
        (Source::Github { repo, .. }, Locked::Github { repo: old, .. }) => repo == old,
        (Source::File { path }, Locked::File { path: old, .. })
        | (Source::Path { path, .. }, Locked::Path { path: old, .. }) => path == old,
        (Source::Registry { name, .. }, Locked::Registry { .. }) => name == &id.name,
        _ => false,
    };
    if !same_source {
        return Err(missing());
    }
    Ok((id, record))
}

/// Reports the newest allowed tag and newest release, or the pinned ref's newest commit.
///
/// Prereleases appear only when the requirement explicitly admits them. Each dependency is
/// compared independently of the rest of the graph; updating still resolves the whole build.
///
/// # Errors
///
/// Returns the resolver's version problem or the tag reader's revision problem.
pub fn github(
    dependency: &Dependency,
    current: &PackageVersion,
    repo: &GithubRepo,
    pin: Option<&GitPin>,
    refs: &Refs,
) -> Result<Option<Message>, Error> {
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
    let (wanted, latest) = match choice {
        Choice::DefaultBranch { commit, .. } | Choice::Rev { commit, .. } => {
            (Version::Commit(commit.clone()), Version::Commit(commit))
        }
        Choice::Versions(tags) => {
            let requirement = match pin {
                Some(GitPin::Requirement(requirement)) => requirement.clone(),
                _ => VersionReq::STAR,
            };
            let wanted = tags
                .iter()
                .rev()
                .find(|tag| requirement.matches(&tag.version))
                .ok_or_else(|| {
                    Error::from(Problem::Version(resolve::Problem::no_match(
                        Origin::Github(repo.clone()),
                        Chain {
                            packages: Vec::new(),
                            requirement: requirement.clone(),
                        },
                        tags.iter().map(|tag| tag.version.clone()).collect(),
                    )))
                })?
                .version
                .clone();
            let latest = tags
                .iter()
                .rev()
                .find(|tag| tag.version.pre.is_empty())
                .map_or_else(
                    || wanted.clone(),
                    |tag| tag.version.clone().max(wanted.clone()),
                );
            (Version::Release(wanted), Version::Release(latest))
        }
    };
    Ok((wanted != current.version || latest > current.version)
        .then(|| line(dependency, current, &wanted, &latest, None)))
}

/// Reports a rebuilt local file or the files the selected folder profile would copy.
///
/// # Errors
///
/// Returns a changed package name or a profile that cannot be built.
pub fn local(
    dependency: &Dependency,
    project: &Manifest,
    current: &PackageVersion,
    record: &Locked,
    package: Package,
) -> Result<Option<Message>, Error> {
    if package.name != current.name {
        return Err(Problem::Name {
            path: record.source(),
            found: package.name,
            wanted: current.name.clone(),
        }
        .into());
    }
    let package = if matches!(dependency.source, Source::Path { .. }) {
        let archive: Vec<_> = package.files.iter().map(|file| &file.path).collect();
        let build = pack::build(
            &package.manifest,
            dependency.profile.as_deref(),
            project,
            &archive,
        )
        .map_err(|error| {
            Error::from(Problem::Profile {
                key: dependency.key.clone(),
                error,
            })
        })?;
        package.copied(&build)
    } else {
        package
    };
    let source = match &dependency.source {
        Source::File { path } | Source::Path { path, .. } => path.as_str(),
        _ => unreachable!("local reports take file or folder dependencies"),
    };
    Ok(
        (package.version != current.version || record.cksum() != Some(&package.cksum)).then(|| {
            line(
                dependency,
                current,
                &package.version,
                &package.version,
                Some(Message::new(Id::SourceChanged).with("source", Shown(source))),
            )
        }),
    )
}

fn line(
    dependency: &Dependency,
    current: &PackageVersion,
    wanted: &Version,
    latest: &Version,
    changed: Option<Message>,
) -> Message {
    Message::new(Id::Outdated)
        .with("package", current.name.to_string())
        .with(
            "alias",
            (dependency.key != current.name.to_string() && dependency.key != current.name.name())
                .then(|| Message::new(Id::AsKey).with("key", Shown(&dependency.key))),
        )
        .with("current", current.version.to_string())
        .with("wanted", wanted.to_string())
        .with("latest", latest.to_string())
        .with("changed", changed)
}
