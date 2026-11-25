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

//! Choosing which version of each package a project installs: the newest each requirement
//! accepts, or the one `pak.lock` pins while it still fits. A build links one version of each
//! package; a candidate `"use"` doesn't pick installs beside it, chosen in a build of its own.
//!
//! A step that lacks a package's versions, or one version's dependencies, returns what it needs
//! and is run again once the caller adds it to [`Known`].
//!
//! The search is backtracking with conflict-directed backjumping, written here: `pubgrub` is
//! MPL-2.0 and pak takes only permissive licenses, and `resolvo`, the one permissive maintained
//! solver that fits, pulls in `getrandom`, which doesn't build for the browser target `pak-core`
//! promises, and would about double its dependencies while saving about no code. Each
//! package's version is a decision; a version ruled out by an earlier decision blames it, and a
//! package with no version left jumps straight back to the latest decision it blames or that
//! wanted it, past every decision that had no part in the conflict.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use semver::{Op, Version, VersionReq};

use crate::lock::{Lock, Locked};
use crate::manifest::{
    self, Dependency, GITHUB_SOURCE, GitPin, GithubRepo, Manifest, PackageName, Source,
};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};
use crate::shown::Shown;

/// The most versions one [`choose`] call tries before it gives up, so no dependency graph keeps
/// it searching for long.
pub const MOST_TRIES: usize = 10_000;

/// Where a package's versions come from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    /// A registry package's versions.
    Registry(PackageName),
    /// A GitHub repository's version tags.
    Github(GithubRepo),
    /// A local package or one repository revision, supplied by the caller.
    Fixed(String),
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Registry(name) => write!(f, "{name}"),
            Self::Github(repo) => write!(f, "{GITHUB_SOURCE}{repo}"),
            Self::Fixed(source) => write!(f, "{}", Shown(source)),
        }
    }
}

/// What one version of a package holds that choosing needs, from its `.pak.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// The package's name.
    pub name: PackageName,
    /// What it depends on.
    pub dependencies: Vec<Dependency>,
    /// The manifest contains dependency overrides that the project must ignore.
    pub has_overrides: bool,
}

/// What the caller has fetched so far.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// Each package's versions, each with whether it is yanked.
    versions: BTreeMap<Origin, BTreeMap<Version, bool>>,
    releases: BTreeMap<Origin, BTreeMap<Version, Release>>,
    names: BTreeMap<Origin, PackageName>,
    fixed: BTreeMap<Origin, VersionReq>,
    unpinned_tags: BTreeMap<GithubRepo, VersionReq>,
}

impl Known {
    /// Records every version tag of `repo`; the caller keeps the tags to look up chosen commits.
    pub fn add_tags(&mut self, repo: GithubRepo, tags: &[crate::tags::Tag]) {
        self.add_versions(
            Origin::Github(repo),
            tags.iter().map(|tag| tag.version.clone()).collect(),
            Vec::new(),
        );
    }

    /// Uses version tags for an unpinned repository while keeping its requirement implicit.
    pub fn use_unpinned_tags(&mut self, repo: GithubRepo) {
        self.unpinned_tags.insert(repo, VersionReq::STAR);
    }

    /// Records the versions `origin` has: `versions` a choice may take, and `yanked`, which a
    /// choice takes only where `pak.lock` pins one. GitHub tags are never yanked.
    pub fn add_versions(&mut self, origin: Origin, versions: Vec<Version>, yanked: Vec<Version>) {
        let versions = yanked
            .into_iter()
            .map(|version| (version, true))
            .chain(versions.into_iter().map(|version| (version, false)))
            .collect();
        self.versions.insert(origin, versions);
    }

    /// Records what one version of `origin` holds.
    pub fn add_release(&mut self, origin: Origin, version: Version, release: Release) {
        self.add_name(origin.clone(), release.name.clone());
        self.releases
            .entry(origin)
            .or_default()
            .insert(version, release);
    }

    /// Records a source's name from its manifest without preparing its dependencies.
    pub fn add_name(&mut self, origin: Origin, name: PackageName) {
        self.names.entry(origin).or_insert(name);
    }

    /// Records a local package or pinned revision and the dependencies of its one build.
    ///
    /// # Panics
    ///
    /// Never: a parsed package version makes a valid exact requirement.
    pub fn add_fixed(&mut self, source: &Source, version: Version, release: Release) -> Origin {
        let origin = fixed_origin(source);
        if self.fixed.contains_key(&origin) {
            return origin;
        }
        let requirement = VersionReq::parse(&format!("={version}"))
            .expect("an exact package version is a requirement");
        self.fixed.insert(origin.clone(), requirement);
        self.add_versions(origin.clone(), vec![version.clone()], Vec::new());
        self.add_release(origin.clone(), version, release);
        origin
    }

    /// How a source is identified with the information supplied so far.
    #[must_use]
    pub fn origin(&self, source: &Source) -> Origin {
        source_origin(source, self)
    }

    pub(crate) fn source_name<'a>(&'a self, source: &'a Source) -> Option<&'a PackageName> {
        match source {
            Source::Path { name, .. } | Source::Registry { name, .. } => Some(name),
            _ => self.names.get(&self.origin(source)),
        }
    }

    fn release(&self, origin: &Origin, version: &Version) -> Option<&Release> {
        self.releases.get(origin)?.get(version)
    }

    /// The package's name, once any of its releases is known.
    fn name<'s>(&'s self, origin: &'s Origin) -> Option<&'s PackageName> {
        match origin {
            Origin::Registry(name) => Some(name),
            Origin::Github(_) | Origin::Fixed(_) => self.names.get(origin),
        }
    }
}

/// Something choosing needs fetched before it can go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// The versions a package has.
    Versions(Origin),
    /// A release's manifest name, to identify an alias before choosing its source.
    Name(Origin, Version),
    /// What one version holds.
    Release(Origin, Version),
}

/// How far choosing got.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// Fetch these, add them to [`Known`] and choose again.
    Need(Vec<Need>),
    /// Every version is chosen.
    Chosen(Choice),
}

/// Each package's chosen version: the build's, and the versions installed beside it.
#[derive(Debug, Clone, Default)]
pub struct Choice {
    /// The version of each package the build links, by where it comes from.
    pub packages: BTreeMap<Origin, Chosen>,
    /// Each version a candidate `"use"` doesn't pick brings that the build doesn't link: the
    /// candidate, and its own dependencies at the versions its build would link.
    pub beside: BTreeSet<(Origin, Chosen)>,
    /// Each of the project's dependency keys with a version to choose, with the package and
    /// version it resolved to.
    pub keys: BTreeMap<String, (Origin, Version)>,
    /// The package names this choice replaced.
    pub overridden: BTreeSet<PackageName>,
    /// What the project should know about the choice.
    pub warnings: Vec<Warning>,
}

impl Choice {
    /// The project's profile pick for an overridden package, shared by all its aliases.
    #[must_use]
    pub fn override_profile<'a>(
        &self,
        project: &'a Manifest,
        origin: &Origin,
        version: &Version,
    ) -> Option<&'a str> {
        let chosen = self
            .packages
            .get(origin)
            .filter(|chosen| &chosen.version == version)
            .or_else(|| {
                self.beside.iter().find_map(|(source, chosen)| {
                    (source == origin && &chosen.version == version).then_some(chosen)
                })
            })?;
        if !self.overridden.contains(&chosen.name) {
            return None;
        }
        project
            .dependencies
            .iter()
            .filter_map(|dependency| {
                let (source, number) = self.keys.get(&dependency.key)?;
                (source == origin && number == version).then_some(dependency)
            })
            .filter_map(|dependency| {
                Some((
                    !project.uses.contains(&dependency.key),
                    dependency.profile.as_deref()?,
                ))
            })
            .min_by_key(|(unpicked, _)| *unpicked)
            .map(|(_, profile)| profile)
    }

    /// Adds the build with candidate `key` in place of the one `"use"` picks: each version it
    /// links that this build doesn't, each key this build lacks, and each warning this build
    /// doesn't give itself, naming that build.
    fn add_candidate(&mut self, key: &str, build: Self) {
        for (origin, chosen) in build.packages {
            if self.packages.get(&origin) != Some(&chosen) {
                self.beside.insert((origin, chosen));
            }
        }
        for (key, resolved) in build.keys {
            self.keys.entry(key).or_insert(resolved);
        }
        self.overridden.extend(build.overridden);
        for warning in build.warnings {
            if self.warnings.contains(&warning) {
                continue;
            }
            let warning = Warning::InBuild {
                key: key.to_owned(),
                warning: Box::new(warning),
            };
            if !self.warnings.contains(&warning) {
                self.warnings.push(warning);
            }
        }
    }
}

/// One package's chosen version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chosen {
    /// The package's name.
    pub name: PackageName,
    /// The version chosen.
    pub version: Version,
}

/// Something about the choice the project should know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// A package settled on an older version than the newest its requirements accept.
    Older {
        /// The package.
        name: PackageName,
        /// The version chosen.
        version: Version,
        /// The newest its requirements accept.
        newest: Version,
        /// Why the newest didn't fit, when one requirement of it shows why.
        because: Option<Because>,
    },
    /// A package in `allowConflicts` is used at a version another package wasn't built for.
    BuiltFor {
        /// The package built for another version.
        by: PackageName,
        /// The package in `allowConflicts`.
        name: PackageName,
        /// What `by` wants.
        requirement: VersionReq,
        /// The version chosen.
        version: Version,
    },
    /// A dependency supplied overrides, which only the project may do.
    IgnoredOverrides(PackageName),
    /// A warning from the build with a candidate `"use"` doesn't pick in place of its pick,
    /// which the build itself doesn't give.
    InBuild {
        /// The candidate's key in `dependencies`.
        key: String,
        /// What that build warns about: [`Self::Older`] or [`Self::BuiltFor`].
        warning: Box<Warning>,
    },
}

/// Why the newest version of a package didn't fit: it needs something another package rules out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Because {
    /// The package the newest version needs.
    pub needs: PackageName,
    /// What it needs of it.
    pub requirement: VersionReq,
    /// The packages it needs it through, its own dependency first; empty when it needs it itself.
    pub through: Vec<PackageName>,
    /// The package that rules it out; `None` for the project.
    pub other: Option<PackageName>,
    /// What that one needs of it.
    pub other_requirement: VersionReq,
}

impl ToMessage for Warning {
    fn to_message(&self) -> Message {
        match self {
            Self::Older {
                name,
                version,
                newest,
                because,
            } => Message::new(Id::UsingOlder)
                .with("package", name.name())
                .with("version", version.to_string())
                .with("newest", newest.to_string())
                .with(
                    "because",
                    because.as_ref().map(|because| because.piece(newest)),
                ),
            Self::BuiltFor {
                by,
                name,
                requirement,
                version,
            } => Message::new(Id::BuiltFor)
                .with("package", by.name())
                .with("name", name.to_string())
                .with("requirement", written(requirement))
                .with("version", version.to_string()),
            Self::IgnoredOverrides(name) => {
                Message::new(Id::IgnoredOverrides).with("package", name.to_string())
            }
            Self::InBuild { key, warning } => Message::new(Id::InBuild)
                .with("key", Shown(key))
                .with("warning", warning.to_message()),
        }
    }
}

impl Because {
    /// Why `newest` didn't fit, as the piece the warning ends with.
    fn piece(&self, newest: &Version) -> Message {
        let through = (!self.through.is_empty())
            .then(|| Message::new(Id::Through).with("through", leading(&self.through)));
        Message::new(Id::Because)
            .with("newest", newest.to_string())
            .with("needs", self.needs.name())
            .with("requirement", written(&self.requirement))
            .with("through", through)
            .with("other", wanter(self.other.as_ref()))
            .with("other_requirement", written(&self.other_requirement))
    }
}

/// Why no choice fits.
pub type Error = crate::problems::Problems<Problem>;

/// The one problem a search stopped at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// No version meets a requirement.
    NoMatch {
        /// Where the versions come from.
        origin: Origin,
        /// The requirement and the chain that wants it, shown when it isn't the project's.
        chain: Chain,
        /// Every version there is, oldest first.
        versions: Vec<Version>,
        /// The newest prerelease the requirement would match if it named it.
        prerelease: Option<Version>,
    },
    /// Packages want versions of one package that no version meets together.
    Conflict {
        /// The package they want.
        package: PackageName,
        /// Each chain that wants it, and what it wants.
        chains: Vec<Chain>,
    },
    /// More than one of the project's dependencies is a package of one name, whatever its owner
    /// or source, which one build links once, and `"use"` doesn't pick one of them.
    SamePackage {
        /// Their keys in `dependencies`, each with the package it is.
        keys: Vec<(String, PackageName)>,
    },
    /// Packages want a package of one name from different sources, which one build links once,
    /// and `"use"` lists none of the project's dependencies on it.
    Sources {
        /// The package they want, as one of the sources holds it.
        package: PackageName,
        /// Each source it is wanted from, with the chain that wants it there.
        chains: Vec<(Origin, Chain)>,
    },
    /// Nothing in any of the project's builds uses this replacement.
    UnusedOverride(PackageName),
    /// The replacement's manifest identifies a different package.
    OverrideName {
        /// The replacement source as written.
        source: String,
        /// The package the override names.
        wanted: PackageName,
        /// The package the source holds.
        found: PackageName,
    },
    /// The search tried [`MOST_TRIES`] versions without settling.
    GaveUp {
        /// The package it was trying then.
        package: PackageName,
    },
}

/// The packages from the project down to one that wants a version, and what it wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain {
    /// Each package from the project's dependency to the one that wants; empty for the project.
    pub packages: Vec<PackageName>,
    /// What the last one wants.
    pub requirement: VersionReq,
}

impl Chain {
    /// Who wants the version: the last package, or the project.
    fn wanter(&self) -> String {
        wanter(self.packages.last())
    }

    /// The chain as a line under a problem, ending at what it wants: `libgfx → @manybyte/libnes
    /// 0.2.0`.
    fn line(&self, wanted: &impl fmt::Display) -> Message {
        let chain = if self.packages.is_empty() {
            wanter(None)
        } else {
            leading(&self.packages)
        };
        Message::new(Id::Chain)
            .with("chain", chain)
            .with("package", wanted.to_string())
            .with("version", written(&self.requirement))
    }
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::NoMatch {
                origin,
                chain,
                versions,
                prerelease,
            } => {
                if versions.is_empty() {
                    return Message::new(Id::NoVersions).with("package", origin.to_string());
                }
                let wanted = written(&chain.requirement);
                let mut message = match (chain.packages.last(), prerelease) {
                    (None, Some(test)) => Message::new(Id::TestVersionOnly)
                        .with("version", wanted)
                        .with("test", test.to_string()),
                    (None, None) => Message::new(Id::NoVersion).with("version", wanted),
                    (Some(parent), _) => Message::new(Id::NeedsMissingVersion)
                        .with("parent", parent.name())
                        .with("version", wanted),
                }
                .with("package", origin.name());
                if chain.packages.len() > 1 {
                    message = message.detail(chain.line(origin));
                }
                if prerelease.is_none() || !chain.packages.is_empty() {
                    message = message.detail(has_versions(versions));
                }
                message
            }
            Self::Conflict { package, chains } => chains.iter().fold(
                Message::new(Id::WantDifferent)
                    .with(
                        "wanters",
                        Value::list(chains.iter().map(Chain::wanter), Join::And),
                    )
                    .with("package", package.name()),
                |message, chain| message.detail(chain.line(package)),
            ),
            Self::SamePackage { keys } => {
                same_package(keys.iter().map(|(key, package)| (key.as_str(), package)))
            }
            Self::Sources { package, chains } => chains.iter().fold(
                Message::new(Id::WantSources)
                    .with(
                        "wanters",
                        Value::list(chains.iter().map(|(_, chain)| chain.wanter()), Join::And),
                    )
                    .with("package", package.name()),
                |message, (origin, chain)| message.detail(chain.line(origin)),
            ),
            Self::UnusedOverride(name) => {
                Message::new(Id::UnusedOverride).with("package", name.to_string())
            }
            Self::OverrideName {
                source,
                wanted,
                found,
            } => Message::new(Id::HoldsOther)
                .with("path", Shown(source))
                .with("wanted", wanted.to_string())
                .with("found", found.to_string()),
            Self::GaveUp { package } => Message::new(Id::GaveUp)
                .with("count", MOST_TRIES)
                .with("package", package.to_string()),
        }
    }
}

display_as_message!(Problem, Warning);

/// Dependencies that are packages of one name, which one build links once: the keys and the one
/// package they all are, or each key with the package it is when the packages differ.
pub(crate) fn same_package<'k>(
    keys: impl IntoIterator<Item = (&'k str, &'k PackageName)>,
) -> Message {
    let keys: Vec<(&str, &PackageName)> = keys.into_iter().collect();
    let name = keys.first().map_or("", |(_, package)| package.name());
    let message = match keys.first() {
        Some((_, first)) if keys.iter().all(|(_, package)| package == first) => {
            Message::new(Id::SamePackageKeys)
                .with(
                    "keys",
                    Value::list(keys.iter().map(|(key, _)| Shown(key)), Join::And),
                )
                .with("others", keys.len().saturating_sub(1))
                .with("package", first.to_string())
        }
        _ => Message::new(Id::SamePackage).with(
            "pairs",
            Value::list(
                keys.iter().map(|(key, package)| {
                    Message::new(Id::KeyIsPackage)
                        .with("key", Shown(key))
                        .with("package", package.to_string())
                }),
                Join::And,
            ),
        ),
    };
    message.with("name", name)
}

/// The candidate swaps for packages of one name, independent of how their versions were found.
/// Each pair replaces the key `"use"` picks with one it doesn't.
pub(crate) fn candidate_swaps<'a, 'p>(
    packages: impl IntoIterator<Item = (&'a str, &'p PackageName)>,
    uses: &[String],
) -> Result<Vec<(&'a str, &'a str)>, Box<Problem>> {
    let uses: BTreeSet<&str> = uses.iter().map(String::as_str).collect();
    let mut by_name: BTreeMap<&str, Vec<(&str, &PackageName)>> = BTreeMap::new();
    for (key, package) in packages {
        by_name
            .entry(package.name())
            .or_default()
            .push((key, package));
    }
    let mut swaps = Vec::new();
    for keys in by_name.into_values().filter(|keys| keys.len() > 1) {
        let mut picked = keys
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| uses.contains(key));
        let first = picked.next();
        let Some(picked) = first.filter(|_| picked.next().is_none()) else {
            return Err(Box::new(Problem::SamePackage {
                keys: keys
                    .into_iter()
                    .map(|(key, package)| (key.to_owned(), package.clone()))
                    .collect(),
            }));
        };
        swaps.extend(
            keys.iter()
                .map(|(key, _)| *key)
                .filter(|key| *key != picked)
                .map(|candidate| (picked, candidate)),
        );
    }
    Ok(swaps)
}

/// Who wants a version: a package by its name after the owner, or the project.
fn wanter(package: Option<&PackageName>) -> String {
    package
        .map_or(manifest::FILE_NAME, PackageName::name)
        .to_owned()
}

/// Packages one leading to the next: `libgfx → sprites`.
fn leading(packages: &[PackageName]) -> String {
    let names: Vec<&str> = packages.iter().map(PackageName::name).collect();
    names.join(" → ")
}

/// A requirement as the spec shows one: a bare version for one `^` or `=` comparator.
fn written(requirement: &VersionReq) -> String {
    let [one] = requirement.comparators.as_slice() else {
        return requirement.to_string();
    };
    if !matches!(one.op, Op::Caret | Op::Exact) {
        return requirement.to_string();
    }
    let mut text = one.major.to_string();
    for part in [one.minor, one.patch].into_iter().flatten() {
        // Writing to a String can't fail.
        let _ = write!(text, ".{part}");
    }
    if !one.pre.is_empty() {
        let _ = write!(text, "-{}", one.pre);
    }
    text
}

/// The versions a package has, as the line under a problem lists them: the releases, or every
/// version when it has no release; the newest few when there are many.
fn has_versions(versions: &[Version]) -> Message {
    const SHOWN: usize = 5;
    let releases: Vec<&Version> = versions
        .iter()
        .filter(|version| version.pre.is_empty())
        .collect();
    let listed = if releases.is_empty() {
        versions.iter().collect()
    } else {
        releases
    };
    let newest = &listed[listed.len().saturating_sub(SHOWN)..];
    let message = if newest.len() < listed.len() {
        Message::new(Id::HasManyVersions).with("count", listed.len())
    } else {
        Message::new(Id::HasVersions)
    };
    message.with(
        "versions",
        Value::list(newest.iter().map(ToString::to_string), Join::And),
    )
}

impl Origin {
    /// The package's name without its owner: `libnes`.
    fn name(&self) -> &str {
        match self {
            Self::Registry(name) => name.name(),
            Self::Github(repo) => repo.name(),
            Self::Fixed(source) => source,
        }
    }
}

impl Problem {
    /// The next step for the problem, when pak knows one: the command that installs a version
    /// there is, what to do about the package that wants one there isn't, or how to settle two
    /// wants.
    #[must_use]
    pub fn resolve(&self) -> Option<Message> {
        let install = |package: String| Message::new(Id::InstallPackage).with("package", package);
        let (origin, chain, versions, prerelease) = match self {
            Self::NoMatch {
                origin,
                chain,
                versions,
                prerelease,
            } => (origin, chain, versions, prerelease),
            Self::Conflict { package, .. } => {
                return Some(Message::new(Id::AllowConflict).with("package", package.name()));
            }
            Self::SamePackage { .. } => return Some(Message::new(Id::ListOneInUse)),
            Self::UnusedOverride(name) => {
                return Some(Message::new(Id::RemoveOverride).with("package", name.to_string()));
            }
            Self::OverrideName { wanted, .. } => {
                return Some(Message::new(Id::PointOverride).with("package", wanted.to_string()));
            }
            Self::Sources { .. } | Self::GaveUp { .. } => return None,
        };
        // Installing it again fails the same way, and the default branch to pin isn't known here.
        if versions.is_empty() {
            return None;
        }
        let newest = versions.iter().rev().find(|version| version.pre.is_empty());
        match (chain.packages.last(), prerelease, newest) {
            (None, Some(test), _) => Some(install(format!("{origin}@{test}"))),
            (None, None, Some(newest)) => Some(install(format!(
                "{origin}@{}.{}",
                newest.major, newest.minor
            ))),
            (Some(parent), _, Some(newest)) => Some(
                Message::new(Id::OlderOrAsk)
                    .with("parent", parent.name())
                    .with("package", origin.name())
                    .with("version", format!("{}.{}", newest.major, newest.minor)),
            ),
            // No release to point an older parent at: only its author can help.
            (Some(parent), _, None) => {
                Some(Message::new(Id::AskAuthor).with("parent", parent.name()))
            }
            _ => None,
        }
    }

    /// No version of `origin` meets what `chain` wants, `versions` oldest first; names the newest
    /// prerelease whose release version would meet it, for asking it by name.
    pub(crate) fn no_match(origin: Origin, chain: Chain, versions: Vec<Version>) -> Self {
        let prerelease = versions
            .iter()
            .rev()
            .find(|version| {
                !version.pre.is_empty()
                    && chain.requirement.matches(&Version::new(
                        version.major,
                        version.minor,
                        version.patch,
                    ))
            })
            .cloned();
        Self::NoMatch {
            origin,
            chain,
            versions,
            prerelease,
        }
    }
}

/// Chooses each package's version: the newest its requirements accept, or the version `lock`
/// pins while every requirement still accepts it.
///
/// The build links the candidates `"use"` picks. Each candidate it doesn't pick is chosen too,
/// with its own dependencies, as if `"use"` picked it instead, so switching `"use"` needs
/// nothing new.
///
/// Local packages and pinned revisions participate once supplied through [`Known::add_fixed`].
/// Each call searches from the start and asks at once for all it can see it needs.
///
/// # Errors
///
/// Returns why no choice fits, the build's or a candidate's, or that the search gave up after
/// [`MOST_TRIES`] versions.
pub fn choose(project: &Manifest, lock: Option<&Lock>, known: &Known) -> Result<Outcome, Error> {
    match Search::new(project, lock, known).choose_every_build() {
        Ok(choice) => Ok(Outcome::Chosen(choice)),
        Err(Halt::Need(needs)) => Ok(Outcome::Need(needs)),
        Err(Halt::Failed(error)) => Err(error),
    }
}

/// How `error` reads: each problem, and the first next step pak knows for one of them.
#[must_use]
pub fn failure(error: &Error) -> crate::problems::Failure {
    crate::problems::Failure {
        errors: error.messages(),
        resolve: error.problems().iter().find_map(Problem::resolve),
    }
}

/// Chooses normally first, then accepts version conflicts for the project's own picks.
/// Names accepted while choosing are added to `project.allow_conflicts` for the host to save.
///
/// # Errors
///
/// Returns conflicts without a project pick, missing versions and every other failure as
/// [`choose`] does. The host saves the setting only after the entire install succeeds.
pub fn choose_allowing_conflicts(
    project: &mut Manifest,
    lock: Option<&Lock>,
    known: &Known,
) -> Result<Outcome, Error> {
    loop {
        let error = match choose(project, lock, known) {
            Ok(outcome) => return Ok(outcome),
            Err(error) => error,
        };
        let mut accepted = false;
        for problem in error.problems() {
            if let Problem::Conflict { package, .. } = problem
                && !project.allow_conflicts.contains(package)
                && (project
                    .overrides
                    .iter()
                    .any(|entry| entry.key == package.to_string())
                    || project.dependencies.iter().any(|dependency| {
                        wanted(dependency, known)
                            .is_some_and(|(origin, _)| known.name(&origin) == Some(package))
                    }))
            {
                project.allow_conflicts.push(package.clone());
                accepted = true;
            }
        }
        if !accepted {
            return Err(error);
        }
    }
}

/// Why a search stopped before choosing.
enum Halt {
    Need(Vec<Need>),
    Failed(Error),
}

impl From<Problem> for Halt {
    fn from(problem: Problem) -> Self {
        Self::Failed(Error::from(problem))
    }
}

/// The package a dependency names and the versions it accepts, when it has a version to choose.
fn wanted<'a>(dependency: &'a Dependency, known: &'a Known) -> Option<(Origin, &'a VersionReq)> {
    let origin = source_origin(&dependency.source, known);
    let requirement = match &dependency.source {
        Source::Registry { requirement, .. }
        | Source::Github {
            pin: Some(GitPin::Requirement(requirement)),
            ..
        } => requirement,
        Source::Github { repo, pin: None } if matches!(origin, Origin::Github(_)) => {
            known.unpinned_tags.get(repo)?
        }
        _ => known.fixed.get(&origin)?,
    };
    Some((origin, requirement))
}

fn source_origin(source: &Source, known: &Known) -> Origin {
    match source {
        Source::Registry { name, .. } => Origin::Registry(name.clone()),
        Source::Github {
            repo,
            pin: Some(GitPin::Requirement(_)),
        } => Origin::Github(repo.clone()),
        Source::Github { repo, pin: None }
            if known.unpinned_tags.contains_key(repo)
                && !known.fixed.contains_key(&fixed_origin(source)) =>
        {
            Origin::Github(repo.clone())
        }
        _ => fixed_origin(source),
    }
}

fn written_requirement(source: &Source) -> Option<&VersionReq> {
    match source {
        Source::Registry { requirement, .. }
        | Source::Github {
            pin: Some(GitPin::Requirement(requirement)),
            ..
        } => Some(requirement),
        Source::Path { version, .. } => version.as_ref(),
        _ => None,
    }
}

fn fixed_origin(source: &Source) -> Origin {
    let written = match source {
        Source::File { path } => format!("file:{path}"),
        Source::Path { path, .. } => format!("path:{path}"),
        Source::Github { .. } => source
            .github_written()
            .expect("a GitHub source has a spelling"),
        Source::Registry { name, .. } => name.to_string(),
    };
    Origin::Fixed(written)
}

/// One of the project's dependencies with a version to choose.
#[derive(Clone)]
struct Root<'a> {
    key: &'a str,
    want: Want<'a>,
}

/// One build of the project: the candidate it takes in place of the one `"use"` picks, if any,
/// the dependencies it chooses versions for, and the keys it uses.
struct Build<'a> {
    candidate: Option<&'a str>,
    roots: Vec<Root<'a>>,
    used: BTreeSet<&'a str>,
}

/// A requirement on a package in the current state of the search.
#[derive(Clone)]
struct Want<'a> {
    origin: Origin,
    requirement: Option<&'a VersionReq>,
    replacement: Option<PackageName>,
    /// The decision whose version wants it; `None` for the project.
    by: Option<usize>,
}

impl Want<'_> {
    fn accepts(&self, version: &Version) -> bool {
        self.requirement
            .is_none_or(|requirement| requirement.matches(version))
    }
}

/// One package's version, decided.
struct Decision {
    origin: Origin,
    /// `None` while a version is being tried.
    version: Option<Version>,
    /// Versions still to try, the next one last.
    untried: Vec<Version>,
    /// Earlier decisions that ruled out a version of this one.
    blamed: BTreeSet<usize>,
    /// The decision whose version first wanted this package; `None` for the project.
    parent: Option<usize>,
    /// Versions given up, each with why, where the clash that ended it shows why.
    gave_way: Vec<(Version, Because)>,
}

/// A clash the search met, with the requirements in play then.
#[derive(Clone)]
enum Clash {
    /// Requirements on one package, each with its chain.
    Versions {
        origin: Origin,
        chains: Vec<Chain>,
        replaced: bool,
    },
    /// One package wanted from different sources, each with the chain that wants it there.
    Sources(PackageName, Vec<(Origin, Chain)>),
}

struct Search<'a> {
    project: &'a Manifest,
    known: &'a Known,
    overrides: BTreeMap<PackageName, (&'a Dependency, Origin)>,
    /// The build's dependencies with a version to choose.
    roots: Vec<Root<'a>>,
    /// The keys the build uses: those `"use"` lists, with a candidate in place of the one it
    /// picks.
    used: BTreeSet<&'a str>,
    /// The versions `pak.lock` pins: tried first, and kept even once yanked.
    pins: BTreeMap<Origin, BTreeSet<Version>>,
    decisions: Vec<Decision>,
    /// The latest clash no version could get past, cut to the fewest of its requirements that
    /// no version meets together: the problem shown if none fits.
    unmet: Option<Clash>,
    /// The latest clash: the problem shown when none was unmet, and why a version gave way.
    last: Option<Clash>,
    tries: usize,
}

impl<'a> Search<'a> {
    fn new(project: &'a Manifest, lock: Option<&Lock>, known: &'a Known) -> Self {
        let mut pins: BTreeMap<Origin, BTreeSet<Version>> = BTreeMap::new();
        for (package, locked) in lock.into_iter().flat_map(Lock::packages) {
            let origin = match locked {
                Locked::Registry { .. } => Origin::Registry(package.name.clone()),
                Locked::Github { repo, .. } => Origin::Github(repo.clone()),
                Locked::File { .. } | Locked::Path { .. } => continue,
            };
            if let Some(version) = package.version.release() {
                pins.entry(origin).or_default().insert(version.clone());
            }
        }
        Self {
            project,
            known,
            overrides: project
                .overrides
                .iter()
                .filter_map(|entry| {
                    let name = PackageName::parse(&entry.key).ok()?;
                    Some((name, (entry, source_origin(&entry.source, known))))
                })
                .collect(),
            roots: Vec::new(),
            used: BTreeSet::new(),
            pins,
            decisions: Vec::new(),
            unmet: None,
            last: None,
            tries: 0,
        }
    }

    /// Chooses the build `"use"` sets, then one for each candidate it doesn't pick, and puts
    /// them together. The tries add up across them, and what any of them needs is asked at once.
    fn choose_every_build(mut self) -> Result<Choice, Halt> {
        let mut needs: Vec<Need> = Vec::new();
        let mut choices: Vec<(Option<&str>, Choice)> = Vec::new();
        for build in self.builds()? {
            self.roots = build.roots;
            self.used = build.used;
            self.decisions.clear();
            self.unmet = None;
            self.last = None;
            match self.run() {
                Ok(()) => choices.push((build.candidate, self.choice())),
                Err(Halt::Need(more)) => {
                    for need in more {
                        if !needs.contains(&need) {
                            needs.push(need);
                        }
                    }
                }
                Err(failed) => return Err(failed),
            }
        }
        if !needs.is_empty() {
            return Err(Halt::Need(needs));
        }
        let mut choices = choices.into_iter();
        let (_, mut choice) = choices
            .next()
            .expect("the build `\"use\"` sets is always chosen first");
        for (key, candidate) in choices {
            let key = key.expect("every build after the first takes a candidate");
            choice.add_candidate(key, candidate);
        }
        Error::unless_empty(
            self.overrides
                .keys()
                .filter(|name| !choice.overridden.contains(*name))
                .cloned()
                .map(Problem::UnusedOverride)
                .collect(),
        )
        .map_err(Halt::Failed)?;
        Ok(choice)
    }

    /// The build `"use"` sets, then one for each candidate it doesn't pick, with that candidate
    /// in place of the one `"use"` picks. The project's dependencies that are packages of one
    /// name, whatever their owner or source, are candidates, and `"use"` picks one of them.
    fn builds(&self) -> Result<Vec<Build<'a>>, Halt> {
        let project = self.project;
        let wants: Vec<_> = project
            .dependencies
            .iter()
            .filter_map(|dependency| self.want(dependency, None))
            .collect();
        self.ask_for_lists(&wants)?;
        self.ask_for_names(&wants)?;
        let all: Vec<_> = project
            .dependencies
            .iter()
            .filter_map(|dependency| {
                Some(Root {
                    key: &dependency.key,
                    want: self.want(dependency, None)?,
                })
            })
            .collect();
        let uses: BTreeSet<&'a str> = project.uses.iter().map(String::as_str).collect();
        let mut representatives = BTreeMap::new();
        for root in &all {
            if let Some(name) = root.want.replacement.as_ref() {
                let picked = representatives.entry(name).or_insert(root.key);
                if uses.contains(root.key) && !uses.contains(*picked) {
                    *picked = root.key;
                }
            }
        }
        let representative = |root: &Root<'a>| {
            root.want
                .replacement
                .as_ref()
                .map_or(root.key, |name| representatives[name])
        };
        let swaps = candidate_swaps(
            all.iter()
                .filter(|root| representative(root) == root.key)
                .filter_map(|root| {
                    Some((
                        root.key,
                        root.want
                            .replacement
                            .as_ref()
                            .or_else(|| self.known.name(&root.want.origin))?,
                    ))
                }),
            &project.uses,
        )
        .map_err(|problem| Halt::from(*problem))?;
        let unpicked: BTreeSet<&str> = swaps.iter().map(|(_, candidate)| *candidate).collect();
        let build = |swap: Option<(&'a str, &'a str)>| {
            let (picked, candidate) = swap.unzip();
            Build {
                candidate,
                roots: all
                    .iter()
                    .filter(|root| {
                        let key = representative(root);
                        Some(key) == candidate || (Some(key) != picked && !unpicked.contains(key))
                    })
                    .cloned()
                    .collect(),
                used: uses
                    .iter()
                    .copied()
                    .filter(|key| Some(*key) != picked)
                    .chain(candidate)
                    .collect(),
            }
        };
        Ok(std::iter::once(None)
            .chain(swaps.into_iter().map(Some))
            .map(build)
            .collect())
    }

    fn used(&self, key: &str) -> bool {
        self.used.contains(key)
    }

    fn want(&self, dependency: &'a Dependency, by: Option<usize>) -> Option<Want<'a>> {
        let source = &dependency.source;
        let replacement = self
            .known
            .source_name(source)
            .and_then(|name| self.overrides.get_key_value(name));
        if let Some((name, (_, origin))) = replacement {
            return Some(Want {
                origin: origin.clone(),
                requirement: written_requirement(source),
                replacement: Some(name.clone()),
                by,
            });
        }
        let (origin, requirement) = wanted(dependency, self.known)?;
        Some(Want {
            origin,
            requirement: Some(requirement),
            replacement: None,
            by,
        })
    }

    /// A replacement takes precedence over the build's pick of a source.
    fn settled(&self, dependency: &'a Dependency, by: usize) -> Option<Want<'a>> {
        let mut want = self.want(dependency, Some(by))?;
        if want.replacement.is_some() {
            return Some(want);
        }
        let name = self.known.name(&want.origin);
        if let Some(root) = self.roots.iter().find(|root| {
            let picked = self.known.name(&root.want.origin);
            name.is_some()
                && root.want.replacement.is_none()
                && ((self.used(root.key)
                    && picked.map(PackageName::name) == name.map(PackageName::name))
                    || (picked == name
                        && matches!(&root.want.origin, Origin::Fixed(source)
                            if source.starts_with("file:") || source.starts_with("path:"))))
        }) {
            want.origin = root.want.origin.clone();
        }
        Some(want)
    }

    /// Asks for every version list `wants` names that isn't known yet, all at once.
    fn ask_for_lists(&self, wants: &[Want]) -> Result<(), Halt> {
        let missing: BTreeSet<&Origin> = wants
            .iter()
            .map(|want| &want.origin)
            .filter(|origin| !self.known.versions.contains_key(*origin))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        Err(Halt::Need(
            missing.into_iter().cloned().map(Need::Versions).collect(),
        ))
    }

    /// A GitHub package's name comes from its `.pak.json`: asks at once for the release each
    /// dependency with no known name would try first. One with no version it accepts is left to
    /// fail as no match.
    fn ask_for_names(&self, wants: &[Want]) -> Result<(), Halt> {
        let mut needs: BTreeMap<&Origin, Need> = BTreeMap::new();
        for want in wants {
            if want.replacement.is_some()
                || self.known.name(&want.origin).is_some()
                || needs.contains_key(&want.origin)
            {
                continue;
            }
            let version = self
                .candidates(&want.origin, std::slice::from_ref(want))
                .0
                .pop();
            if self.overrides.is_empty() {
                if let Some(version) = version {
                    needs.insert(&want.origin, Need::Release(want.origin.clone(), version));
                }
            } else if let Some(version) =
                version.or_else(|| self.eligible(&want.origin).next_back().cloned())
            {
                needs.insert(&want.origin, Need::Name(want.origin.clone(), version));
            }
        }
        if needs.is_empty() {
            return Ok(());
        }
        Err(Halt::Need(needs.into_values().collect()))
    }

    /// `first`, then the release each package still to decide would try first, when it isn't
    /// known, so the caller fetches them together rather than one per call.
    fn with_first_tries(&self, first: Need) -> Vec<Need> {
        let wants = self.wants();
        let decided: BTreeSet<&Origin> = self.decisions.iter().map(|d| &d.origin).collect();
        let undecided: BTreeSet<&Origin> = wants
            .iter()
            .map(|want| &want.origin)
            .filter(|origin| !decided.contains(origin) && self.known.versions.contains_key(*origin))
            .collect();
        let mut needs = vec![first];
        needs.extend(undecided.into_iter().filter_map(|origin| {
            let version = self.candidates(origin, &wants).0.pop()?;
            self.known
                .release(origin, &version)
                .is_none()
                .then(|| Need::Release(origin.clone(), version))
        }));
        needs
    }

    /// Decides every wanted package's version, jumping back on each conflict.
    fn run(&mut self) -> Result<(), Halt> {
        loop {
            let wants = self.wants();
            let decided: BTreeSet<&Origin> = self.decisions.iter().map(|d| &d.origin).collect();
            let Some(next) = wants.iter().find(|want| !decided.contains(&want.origin)) else {
                return Ok(());
            };
            self.ask_for_lists(&wants)?;
            if !self.overrides.is_empty() {
                self.ask_for_names(&wants)?;
                self.check_replacements(&wants)?;
            }
            let (origin, parent) = (next.origin.clone(), next.by);
            let (untried, mut blamed) = self.candidates(&origin, &wants);
            if untried.is_empty() {
                let chains = self.chains(&origin, &wants);
                let replaced = wants
                    .iter()
                    .any(|want| want.origin == origin && want.replacement.is_some());
                self.record(Clash::Versions {
                    origin,
                    chains,
                    replaced,
                });
                blamed.extend(parent);
                self.jump(blamed)?;
            } else {
                self.decisions.push(Decision {
                    origin,
                    version: None,
                    untried,
                    blamed,
                    parent,
                    gave_way: Vec::new(),
                });
            }
            self.settle()?;
        }
    }

    /// Each requirement in the current state: the project's, then each decided version's.
    fn wants(&self) -> Vec<Want<'a>> {
        let mut wants: Vec<_> = self.roots.iter().map(|root| root.want.clone()).collect();
        for (index, decision) in self.decisions.iter().enumerate() {
            let Some(version) = &decision.version else {
                continue;
            };
            let release = self.decided_release(&decision.origin, version);
            wants.extend(
                release
                    .dependencies
                    .iter()
                    .filter_map(|dependency| self.settled(dependency, index)),
            );
        }
        let replacements: BTreeSet<_> = wants
            .iter()
            .filter_map(|want| want.replacement.clone())
            .collect();
        wants.extend(replacements.into_iter().filter_map(|name| {
            let (entry, _) = &self.overrides[&name];
            let (origin, requirement) = wanted(entry, self.known)?;
            Some(Want {
                origin,
                requirement: Some(requirement),
                replacement: None,
                by: None,
            })
        }));
        wants
    }

    fn check_replacements(&self, wants: &[Want]) -> Result<(), Halt> {
        for name in wants
            .iter()
            .filter_map(|want| want.replacement.as_ref())
            .collect::<BTreeSet<_>>()
        {
            let (entry, origin) = &self.overrides[name];
            if let Some(found) = self.known.name(origin) {
                self.check_replacement_name(name, found)?;
            }
            if let Some(requirement) = written_requirement(&entry.source)
                && !matches!(entry.source, Source::Path { .. })
                && !self
                    .eligible(origin)
                    .any(|version| requirement.matches(version))
            {
                return Err(Halt::from(Problem::no_match(
                    origin.clone(),
                    self.chain(None, requirement),
                    self.eligible(origin).cloned().collect(),
                )));
            }
        }
        Ok(())
    }

    fn check_replacement_name(
        &self,
        wanted: &PackageName,
        found: &PackageName,
    ) -> Result<(), Halt> {
        if wanted == found {
            return Ok(());
        }
        let (entry, _) = &self.overrides[wanted];
        let source = match &entry.source {
            Source::File { path } | Source::Path { path, .. } => path.to_string(),
            Source::Registry { name, .. } => name.to_string(),
            source @ Source::Github { .. } => source
                .github_written()
                .expect("a GitHub source has a spelling"),
        };
        Err(Halt::from(Problem::OverrideName {
            source,
            wanted: wanted.clone(),
            found: found.clone(),
        }))
    }

    fn decided_release(&self, origin: &Origin, version: &Version) -> &'a Release {
        self.known
            .release(origin, version)
            .expect("a version is decided only once its release is known")
    }

    /// Whether a requirement from `by` limits `origin`: the project's always do; a package's
    /// don't when `allowConflicts` lists `origin` and the project picks its version itself.
    fn binds(&self, want: &Want) -> bool {
        if let Some(name) = &want.replacement {
            return !self.project.allow_conflicts.contains(name);
        }
        want.by.is_none()
            || !self
                .roots
                .iter()
                .any(|root| root.want.origin == want.origin)
            || self
                .known
                .name(&want.origin)
                .is_none_or(|name| !self.project.allow_conflicts.contains(name))
    }

    /// The requirements in `wants` that limit `origin`.
    fn binding<'w, 'r>(
        &self,
        origin: &Origin,
        wants: &'w [Want<'r>],
    ) -> impl Iterator<Item = &'w Want<'r>> {
        wants
            .iter()
            .filter(move |want| want.origin == *origin && self.binds(want))
    }

    /// The chain to each requirement in `wants` that limits `origin`.
    fn chains(&self, origin: &Origin, wants: &[Want]) -> Vec<Chain> {
        self.binding(origin, wants)
            .map(|want| self.chain(want.by, want.requirement.unwrap_or(&VersionReq::STAR)))
            .collect()
    }

    fn pinned(&self, origin: &Origin, version: &Version) -> bool {
        self.pins
            .get(origin)
            .is_some_and(|pins| pins.contains(version))
    }

    /// The versions of `origin` a choice may take, oldest first: each one not yanked, and a
    /// yanked one `pak.lock` pins.
    fn eligible<'s>(&'s self, origin: &'s Origin) -> impl DoubleEndedIterator<Item = &'s Version> {
        self.known.versions[origin]
            .iter()
            .filter(move |&(version, &yanked)| !yanked || self.pinned(origin, version))
            .map(|(version, _)| version)
    }

    /// The versions of `origin` every requirement accepts, the next to try last, and the
    /// decisions whose requirements ruled out the others. The versions `pak.lock` pins go last,
    /// to be tried first.
    fn candidates(&self, origin: &Origin, wants: &[Want]) -> (Vec<Version>, BTreeSet<usize>) {
        let binding: Vec<&Want> = self.binding(origin, wants).collect();
        let mut untried = Vec::new();
        let mut blamed = BTreeSet::new();
        for version in self.eligible(origin) {
            let ruled_out: Vec<Option<usize>> = binding
                .iter()
                .filter(|want| !want.accepts(version))
                .map(|want| want.by)
                .collect();
            if ruled_out.is_empty() {
                untried.push(version.clone());
            } else if !ruled_out.contains(&None) {
                blamed.extend(ruled_out.into_iter().flatten().min());
            }
        }
        untried.sort_by_key(|version| self.pinned(origin, version));
        (untried, blamed)
    }

    /// Gives the latest decision the next version that fits every earlier one, jumping back
    /// when none is left.
    fn settle(&mut self) -> Result<(), Halt> {
        let known = self.known;
        loop {
            let top = self.decisions.len() - 1;
            let decision = &self.decisions[top];
            let origin = decision.origin.clone();
            let Some(version) = decision.untried.last().cloned() else {
                let Decision {
                    mut blamed, parent, ..
                } = self.decisions.remove(top);
                blamed.extend(parent);
                self.jump(blamed)?;
                continue;
            };
            let Some(release) = known.release(&origin, &version) else {
                return Err(Halt::Need(
                    self.with_first_tries(Need::Release(origin, version)),
                ));
            };
            if !self.overrides.is_empty() {
                for wanted in self
                    .wants()
                    .iter()
                    .filter(|want| want.origin == origin)
                    .filter_map(|want| want.replacement.as_ref())
                {
                    self.check_replacement_name(wanted, &release.name)?;
                }
            }
            if self.tries == MOST_TRIES {
                return Err(Halt::from(Problem::GaveUp {
                    package: release.name.clone(),
                }));
            }
            self.tries += 1;
            self.decisions[top].untried.pop();
            match self.fits(top, &origin, &version, release) {
                Ok(()) => {
                    self.decisions[top].version = Some(version);
                    return Ok(());
                }
                Err(blamed) => {
                    let because = self.because(&release.name);
                    let decision = &mut self.decisions[top];
                    decision.blamed.extend(blamed);
                    decision
                        .gave_way
                        .extend(because.map(|because| (version, because)));
                }
            }
        }
    }

    /// Whether `version` fits every decided version: no package from another source has the
    /// same name, and its requirements accept every decided version, its own included. The
    /// first clash is recorded with the requirements in play, and the earlier decision it blames
    /// returned.
    fn fits(
        &mut self,
        top: usize,
        origin: &Origin,
        version: &Version,
        release: &'a Release,
    ) -> Result<(), Option<usize>> {
        let same_package = self.decisions[..top]
            .iter()
            .enumerate()
            .find(|(_, decided)| {
                decided.origin != *origin
                    && decided.version.as_ref().is_some_and(|decided_version| {
                        self.decided_release(&decided.origin, decided_version)
                            .name
                            .name()
                            == release.name.name()
                    })
            });
        if let Some((index, decided)) = same_package {
            let wants = self.wants();
            let chains = [&decided.origin, origin]
                .into_iter()
                .map(|source| {
                    let want = wants
                        .iter()
                        .find(|want| want.origin == *source)
                        .expect("a package is decided only while wanted");
                    (
                        source.clone(),
                        self.chain(want.by, want.requirement.unwrap_or(&VersionReq::STAR)),
                    )
                })
                .collect();
            self.record(Clash::Sources(release.name.clone(), chains));
            return Err(Some(index));
        }
        let decided: BTreeMap<&Origin, (usize, &Version)> = self.decisions[..top]
            .iter()
            .enumerate()
            .filter_map(|(index, d)| Some((&d.origin, (index, d.version.as_ref()?))))
            .collect();
        let clash = release
            .dependencies
            .iter()
            .filter_map(|dependency| self.settled(dependency, top))
            .find_map(|want| {
                if !self.binds(&want) {
                    return None;
                }
                let (blamed, decided_version) = if want.origin == *origin {
                    (None, version)
                } else {
                    let (index, decided_version) = decided.get(&want.origin)?;
                    (Some(*index), *decided_version)
                };
                (!want.accepts(decided_version)).then_some((want, blamed))
            });
        let Some((want, blamed)) = clash else {
            return Ok(());
        };
        let requirement = want.requirement.expect("an unconstrained want always fits");
        let mut packages = self.chain(self.decisions[top].parent, requirement).packages;
        packages.push(release.name.clone());
        let mut chains = self.chains(&want.origin, &self.wants());
        let replaced = want.replacement.is_some();
        if let Some(name) = &want.replacement {
            let (entry, _) = &self.overrides[name];
            if let Some((_, requirement)) = wanted(entry, self.known) {
                let replacement = self.chain(None, requirement);
                if !chains.contains(&replacement) {
                    chains.push(replacement);
                }
            }
        }
        chains.push(Chain {
            packages,
            requirement: requirement.clone(),
        });
        self.record(Clash::Versions {
            origin: want.origin,
            chains,
            replaced,
        });
        Err(blamed)
    }

    /// Keeps `clash` as the last, and as the latest unmet when no version meets the fewest of
    /// its requirements together.
    fn record(&mut self, clash: Clash) {
        match &clash {
            Clash::Versions {
                origin,
                chains,
                replaced,
            } => {
                if let Some(fewest) = self.fewest(origin, chains) {
                    let chains = if *replaced {
                        chains.clone()
                    } else {
                        fewest.into_iter().cloned().collect()
                    };
                    self.unmet = Some(Clash::Versions {
                        origin: origin.clone(),
                        chains,
                        replaced: *replaced,
                    });
                }
            }
            Clash::Sources(..) => self.unmet = Some(clash.clone()),
        }
        self.last = Some(clash);
    }

    /// The packages from the project down to decision `by`, wanting `requirement`.
    fn chain(&self, mut by: Option<usize>, requirement: &VersionReq) -> Chain {
        let mut packages = Vec::new();
        while let Some(index) = by {
            packages.push(self.decision_name(index));
            by = self.decisions[index].parent;
        }
        packages.reverse();
        Chain {
            packages,
            requirement: requirement.clone(),
        }
    }

    /// Goes back to the latest decision in `blamed`, which keeps why its version gave way, then
    /// tries its next version and blames the rest; with none to blame, nothing fits.
    fn jump(&mut self, mut blamed: BTreeSet<usize>) -> Result<(), Halt> {
        let Some(latest) = blamed.pop_last() else {
            return Err(self.problem());
        };
        self.decisions.truncate(latest + 1);
        let because = self.because(&self.decision_name(latest));
        let decision = &mut self.decisions[latest];
        let version = decision
            .version
            .take()
            .expect("a decision is blamed only once its version is set");
        decision
            .gave_way
            .extend(because.map(|because| (version, because)));
        decision.blamed.extend(blamed);
        Ok(())
    }

    /// The problem the latest clash no version could get past shows, or else the last clash.
    fn problem(&self) -> Halt {
        let clash = self
            .unmet
            .as_ref()
            .or(self.last.as_ref())
            .expect("a search fails only after a clash");
        let (origin, chains) = match clash {
            Clash::Versions { origin, chains, .. } => (origin, chains),
            Clash::Sources(package, chains) => {
                return Halt::from(Problem::Sources {
                    package: package.clone(),
                    chains: chains.clone(),
                });
            }
        };
        if let [_, _, ..] = chains.as_slice() {
            let Some(package) = self.known.name(origin).cloned() else {
                return self.name_needed(origin);
            };
            return Halt::from(Problem::Conflict {
                package,
                chains: chains.clone(),
            });
        }
        let chain = chains
            .first()
            .expect("each clash records a requirement that limits its package")
            .clone();
        let versions: Vec<Version> = self.eligible(origin).cloned().collect();
        Halt::from(Problem::no_match(origin.clone(), chain, versions))
    }

    /// The fewest of `chains`, never none, that no version of `origin` meets together, the
    /// project's let go first; `None` when one version meets them all.
    fn fewest<'c>(&self, origin: &Origin, chains: &'c [Chain]) -> Option<Vec<&'c Chain>> {
        let versions: Vec<&Version> = self.eligible(origin).collect();
        let none_fits = |chains: &[&Chain]| {
            !versions.iter().any(|version| {
                chains
                    .iter()
                    .all(|chain| chain.requirement.matches(version))
            })
        };
        let mut kept: Vec<&Chain> = chains.iter().collect();
        if !none_fits(&kept) {
            return None;
        }
        let mut order = kept.clone();
        order.sort_by_key(|chain| !chain.packages.is_empty());
        for chain in order {
            let without: Vec<&Chain> = kept
                .iter()
                .copied()
                .filter(|other| !std::ptr::eq(*other, chain))
                .collect();
            if !without.is_empty() && none_fits(&without) {
                kept = without;
            }
        }
        Some(kept)
    }

    fn name_needed(&self, origin: &Origin) -> Halt {
        let newest = self
            .eligible(origin)
            .next_back()
            .expect("a package with a conflict over its versions has some")
            .clone();
        Halt::Need(vec![Need::Release(origin.clone(), newest)])
    }

    fn choice(&self) -> Choice {
        let wants = self.wants();
        let mut choice = Choice::default();
        for (index, decision) in self.decisions.iter().enumerate() {
            let version = decision
                .version
                .clone()
                .expect("a finished search has every version");
            let name = self.decision_name(index);
            choice
                .warnings
                .extend(self.older(index, &name, &version, &wants));
            if self
                .decided_release(&decision.origin, &version)
                .has_overrides
            {
                choice
                    .warnings
                    .push(Warning::IgnoredOverrides(name.clone()));
            }
            for (by, want) in wants
                .iter()
                .filter_map(|want| Some((want.by?, want)))
                .filter(|(_, want)| {
                    want.origin == decision.origin && !self.binds(want) && !want.accepts(&version)
                })
            {
                choice.warnings.push(Warning::BuiltFor {
                    by: self.decision_name(by),
                    name: name.clone(),
                    requirement: want
                        .requirement
                        .expect("an unconstrained want always fits")
                        .clone(),
                    version: version.clone(),
                });
            }
            choice
                .packages
                .insert(decision.origin.clone(), Chosen { name, version });
        }
        choice.overridden = wants
            .iter()
            .filter_map(|want| want.replacement.clone())
            .collect();
        choice.keys = self
            .roots
            .iter()
            .map(|root| {
                let chosen = choice
                    .packages
                    .get(&root.want.origin)
                    .expect("a finished search decides every root");
                (
                    root.key.to_owned(),
                    (root.want.origin.clone(), chosen.version.clone()),
                )
            })
            .collect();
        choice
    }

    fn decision_name(&self, index: usize) -> PackageName {
        let decision = &self.decisions[index];
        let version = decision
            .version
            .as_ref()
            .expect("a decision is named only once its version is set");
        self.decided_release(&decision.origin, version).name.clone()
    }

    /// A warning when decision `index` settled below the newest version its requirements
    /// accept, unless `pak.lock` pins it there.
    fn older(
        &self,
        index: usize,
        name: &PackageName,
        version: &Version,
        wants: &[Want],
    ) -> Option<Warning> {
        let decision = &self.decisions[index];
        let origin = &decision.origin;
        if self.pinned(origin, version) {
            return None;
        }
        let newest = self.eligible(origin).rev().find(|candidate| {
            self.binding(origin, wants)
                .all(|want| want.accepts(candidate))
        })?;
        (newest > version).then(|| Warning::Older {
            name: name.clone(),
            version: version.clone(),
            newest: newest.clone(),
            because: decision
                .gave_way
                .iter()
                .find(|(gave_way, _)| gave_way == newest)
                .map(|(_, because)| because.clone()),
        })
    }

    /// Why the version a package named `name` was on gave way, from the last clash: a
    /// requirement it leads to, and another on the same package that no version meets with it.
    fn because(&self, name: &PackageName) -> Option<Because> {
        let Some(Clash::Versions { origin, chains, .. }) = &self.last else {
            return None;
        };
        let (mine, through) = chains.iter().find_map(|chain| {
            let at = chain.packages.iter().position(|package| package == name)?;
            Some((chain, &chain.packages[at + 1..]))
        })?;
        let other = chains.iter().find(|other| {
            !other.packages.contains(name)
                && !self.eligible(origin).any(|version| {
                    mine.requirement.matches(version) && other.requirement.matches(version)
                })
        })?;
        Some(Because {
            needs: self.known.name(origin)?.clone(),
            requirement: mine.requirement.clone(),
            through: through.to_vec(),
            other: other.packages.last().cloned(),
            other_requirement: other.requirement.clone(),
        })
    }
}
