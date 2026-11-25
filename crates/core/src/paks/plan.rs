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

//! What `pak install` changes for the `.pak` files and package folders a project depends on,
//! worked out from the source packages, `pak.lock`, and the folders and links in `.paks/`.

use std::collections::{BTreeMap, BTreeSet};

use super::Used;
use crate::install::Package;
use crate::lock::{self, Lock, Locked, NonEmpty, PackageVersion, Standing, Version};
use crate::manifest::{self, DependencyPath, GithubRepo, PackageName};
use crate::message::{Id, Message, ToMessage, display_as_message};
use crate::pack::Cksum;
use crate::problems::Problems;
use crate::resolve;

/// Where a package on this machine is: a `.pak` file, or the package's project folder (a path
/// dependency).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    File(DependencyPath),
    Folder(DependencyPath),
    /// A repository file fetched at one commit, selected by a tag or a revision pin.
    Github {
        repo: GithubRepo,
        rev: NonEmpty,
        reference: String,
        is_tag: bool,
        fallback: bool,
    },
}

impl Location {
    #[must_use]
    pub fn path(&self) -> Option<&DependencyPath> {
        match self {
            Self::File(path) | Self::Folder(path) => Some(path),
            Self::Github { .. } => None,
        }
    }

    /// The source and reference as a person names it.
    #[must_use]
    pub fn shown(&self) -> String {
        match self {
            Self::File(path) | Self::Folder(path) => path.to_string(),
            Self::Github {
                repo,
                reference,
                is_tag,
                ..
            } => {
                if *is_tag {
                    format!("github:{repo} tag {reference}")
                } else {
                    format!("github:{repo}#{reference}")
                }
            }
        }
    }

    /// What `pak.lock` records for the package read from here with files of checksum `cksum`.
    fn locked(&self, cksum: &Cksum, installed: Option<&Cksum>) -> Locked {
        let installed = installed.cloned();
        match self {
            Self::File(path) => Locked::File {
                path: path.clone(),
                cksum: cksum.clone(),
                installed,
            },
            Self::Github { repo, rev, .. } => Locked::Github {
                repo: repo.clone(),
                rev: rev.clone(),
                cksum: cksum.clone(),
                installed,
            },
            Self::Folder(path) => Locked::Path {
                path: path.clone(),
                cksum: Some(cksum.clone()),
                installed,
                git: None,
                rev: None,
            },
        }
    }
}

/// A dependency on a package on this machine, with the package read from there.
#[derive(Debug, Clone, Copy)]
pub struct Dependency<'a> {
    /// Its key in `.pak.json`.
    pub key: &'a str,
    pub source: &'a Location,
    pub profile: Option<&'a str>,
    pub package: &'a Package,
    /// The selected files' checksum when it differs from the package's checksum.
    pub installed: Option<&'a Cksum>,
    /// The source as `.pak.json` writes it, when it differs from where it was read.
    pub wants: Option<&'a str>,
    /// `pak update` or `pak install <pkg>` asked for its newest version; a changed version
    /// otherwise comes from a changed requirement.
    pub refreshed: bool,
}

/// The packages and links found in the install folder before a plan runs.
#[derive(Debug, Default)]
pub struct InstallState {
    pub present: BTreeMap<PackageVersion, Present>,
    pub linked: BTreeSet<PackageVersion>,
}

/// The contents of a versioned folder and its previous profile, when identifiable.
#[derive(Debug)]
pub struct Present {
    pub cksum: Cksum,
    pub profile: Option<String>,
}

/// What an install changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Each dependency's package, by package name, with whether its folder is to be written.
    pub packages: Vec<(PackageVersion, bool)>,
    /// Each package `pak.lock` records that no dependency reaches any more, to remove.
    pub removed: Vec<PackageVersion>,
    /// Each package no dependency reaches any more, whose link goes.
    pub unlinked: Vec<PackageName>,
    /// The packages selected for the build, by package name.
    pub used: Vec<Used>,
    /// What `pak.lock` records afterwards.
    pub lock: Lock,
    /// Whether `pak.lock` is saved: its text changes, and the project has or had a dependency.
    pub saves_lock: bool,
    /// A line per change, by package name, removals last.
    pub lines: Vec<Line>,
    /// Warnings shown after the completed changes.
    pub warnings: Vec<Message>,
}

/// A line an install reports, with the package it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub package: PackageVersion,
    pub text: Message,
}

/// Why an install can't go ahead; nothing has been written.
pub type Error = Problems<Problem>;

/// One reason an install can't go ahead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Two or more dependencies hold one package, and one build links one.
    SamePackage {
        keys: Vec<String>,
        package: PackageName,
    },
    /// Candidates need exactly one key in `"use"`.
    Candidates(resolve::Problem),
    /// Distinct sources would overwrite one versioned folder.
    Sources {
        package: PackageVersion,
        sources: Vec<(String, String)>,
    },
    /// `--locked`: the file was rebuilt since `pak.lock` recorded it.
    Changed { path: DependencyPath },
    /// A locked GitHub source changed.
    GithubChanged {
        key: String,
        source: String,
        version: String,
    },
    /// `--locked`: the path dependency `key` picks another profile, so other files are copied.
    ProfileChanged { key: String },
    /// `--locked`: the project has dependencies and no `pak.lock`.
    NoLock,
    /// `--locked`: `pak.lock` records nothing for the dependency `key`.
    NotLocked { key: String },
    /// `--locked`: `pak.lock` records a package no dependency reaches.
    Unreached { package: PackageVersion },
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::SamePackage { keys, package } => {
                resolve::same_package(keys.iter().map(|key| (key.as_str(), package)))
            }
            Self::Candidates(problem) => problem.to_message(),
            Self::Sources { package, sources } => {
                let width = sources
                    .iter()
                    .map(|(key, _)| key.chars().count())
                    .max()
                    .unwrap_or(0);
                sources.iter().fold(
                    Message::new(Id::TwoSources)
                        .with("package", package.name.to_string())
                        .with("version", package.version.to_string()),
                    |message, (key, source)| {
                        let padding = " ".repeat(width - key.chars().count());
                        message.detail(
                            Message::new(Id::SourceLine)
                                .with("key", format!("{key}{padding}"))
                                .with("source", source.as_str()),
                        )
                    },
                )
            }
            Self::Changed { path } => Message::new(Id::LockedChanged).with("file", path.as_str()),
            Self::GithubChanged {
                key,
                source,
                version,
            } => Message::new(Id::GithubLocked)
                .with("key", key.as_str())
                .with("source", source.as_str())
                .with("version", version.as_str()),
            Self::ProfileChanged { key } => {
                Message::new(Id::LockedProfile).with("key", key.as_str())
            }
            Self::NoLock => Message::new(Id::NotFound).with("path", lock::FILE_NAME),
            Self::NotLocked { key } => Message::new(Id::LockedMissing).with("key", key.as_str()),
            Self::Unreached { package } => Message::new(Id::LockedUnused)
                .with("package", package.name.to_string())
                .with("version", package.version.to_string()),
        }
    }
}

display_as_message!(Problem);

/// The next step for `error`: taking a rebuilt file, bringing `pak.lock` up to date, or picking
/// one of two dependencies on one package.
#[must_use]
pub fn resolve(error: &Error) -> Message {
    let problems = error.problems();
    if let Some(Problem::Sources { package, .. }) = problems
        .iter()
        .find(|problem| matches!(problem, Problem::Sources { .. }))
    {
        return Message::new(Id::RenameFork).with("name", package.name.name());
    }
    if problems
        .iter()
        .any(|problem| matches!(problem, Problem::Candidates(_)))
    {
        return Message::new(Id::ListOneInUse);
    }
    Message::new(
        if problems
            .iter()
            .any(|problem| matches!(problem, Problem::SamePackage { .. }))
        {
            Id::RemoveOne
        } else if problems
            .iter()
            .all(|problem| matches!(problem, Problem::Changed { .. }))
        {
            Id::RunInstall
        } else {
            Id::InstallAndCommit
        },
    )
}

/// How `error` reads: each problem, and the next step [`resolve`] gives.
#[must_use]
pub fn failure(error: &Error) -> crate::problems::Failure {
    crate::problems::Failure {
        errors: error.messages(),
        resolve: Some(resolve(error)),
    }
}

/// The project's build picks and replacement declarations.
#[derive(Debug, Clone, Copy)]
pub struct Selection<'a> {
    /// Dependency keys the build links.
    pub uses: &'a [String],
    /// Replacements that allow several keys to share one build.
    pub overrides: &'a [manifest::Dependency],
}

impl<'a> From<&'a [String]> for Selection<'a> {
    fn from(uses: &'a [String]) -> Self {
        Self {
            uses,
            overrides: &[],
        }
    }
}

impl<'a, const N: usize> From<&'a [String; N]> for Selection<'a> {
    fn from(uses: &'a [String; N]) -> Self {
        Self::from(uses.as_slice())
    }
}

/// What installing `dependencies` changes, given `lock` (`None` when the project has none yet),
/// and the folders and links in `state`. `locked` refuses any change to `pak.lock`.
///
/// A package's folder is written when it is missing, its file was rebuilt, `pak.lock` has no
/// record of it, or the installed files differ from the selected files. Keys sharing a
/// replacement are recorded as aliases of the same package and source.
///
/// # Errors
///
/// Returns every reason the install can't go ahead.
///
/// # Panics
///
/// Never: each alias is recorded after its package.
pub fn plan<'a>(
    dependencies: &[Dependency<'_>],
    lock: Option<&Lock>,
    state: &InstallState,
    locked: bool,
    selection: impl Into<Selection<'a>>,
) -> Result<Plan, Error> {
    let selection = selection.into();
    let empty = Lock::default();
    let old = lock.unwrap_or(&empty);
    let mut sorted: Vec<_> = dependencies.iter().collect();
    let mut aliases = group_replacements(&mut sorted, selection);
    let keys: Vec<_> = sorted
        .iter()
        .map(|dependency| (dependency.key, &dependency.package.name))
        .collect();
    sorted.sort_by(|a, b| a.package.name.cmp(&b.package.name));
    let mut problems = same_packages(&sorted);
    Problems::unless_empty(std::mem::take(&mut problems))?;
    let swaps = resolve::candidate_swaps(keys, selection.uses)
        .map_err(|problem| Error::from(Problem::Candidates(*problem)))?;
    let unpicked: BTreeSet<&str> = swaps.iter().map(|(_, candidate)| *candidate).collect();
    let candidates: BTreeSet<&str> = swaps
        .iter()
        .flat_map(|(picked, candidate)| [*picked, *candidate])
        .collect();
    if locked && lock.is_none() && !sorted.is_empty() {
        problems.push(Problem::NoLock);
    }

    let mut plan = Plan {
        packages: Vec::new(),
        removed: Vec::new(),
        unlinked: Vec::new(),
        used: Vec::new(),
        lock: Lock::default(),
        saves_lock: false,
        lines: Vec::new(),
        warnings: Vec::new(),
    };
    let mut updated = BTreeSet::new();
    for dependency in &sorted {
        let is_used = !unpicked.contains(dependency.key);
        let (standing, switched) = add_dependency(&mut plan, dependency, old, state, is_used);
        if let Some(aliases) = aliases.remove(dependency.key) {
            let id = dependency.package.id();
            for alias in aliases {
                if locked && lock.is_some() && old.aliases().get(&alias) != Some(&id) {
                    problems.push(Problem::NotLocked {
                        key: alias.to_string(),
                    });
                }
                plan.lock
                    .alias(alias, id.clone())
                    .expect("the replacement was just recorded");
            }
        }
        if candidates.contains(dependency.key) {
            name_the_key(&mut plan, dependency);
        }
        if matches!(standing, Standing::Changed { .. }) {
            updated.insert(&dependency.package.name);
        }
        if locked
            && lock.is_some()
            && let Some(problem) = locked_problem(dependency, &standing, switched)
        {
            problems.push(problem);
        }
    }

    remove_unreached(&mut plan, &sorted, old, &updated, locked, &mut problems);
    for name in sorted
        .iter()
        .map(|dependency| &dependency.package.name)
        .chain(state.linked.iter().map(|id| &id.name))
    {
        if !plan.used.iter().any(|used| used.name == *name) && !plan.unlinked.contains(name) {
            plan.unlinked.push(name.clone());
        }
    }
    plan.saves_lock = (lock.is_some() || !sorted.is_empty())
        && lock.map(Lock::to_text) != Some(plan.lock.to_text());
    Problems::unless_empty(problems)?;
    plan.warnings = owner_warnings(&sorted);
    Ok(plan)
}

fn group_replacements<'a>(
    dependencies: &mut Vec<&Dependency<'a>>,
    selection: Selection<'_>,
) -> BTreeMap<&'a str, Vec<NonEmpty>> {
    let Selection { uses, overrides } = selection;
    let mut aliases = BTreeMap::<_, Vec<_>>::new();
    if overrides.is_empty() {
        return aliases;
    }
    let override_names: BTreeSet<_> = overrides.iter().map(|entry| entry.key.as_str()).collect();
    let mut primary = BTreeMap::new();
    for &dependency in dependencies.iter() {
        if override_names.contains(dependency.package.name.to_string().as_str()) {
            let selected = primary.entry(dependency.package.id()).or_insert(dependency);
            if selected.source == dependency.source
                && uses.iter().any(|key| key == dependency.key)
                && !uses.iter().any(|key| key == selected.key)
            {
                *selected = dependency;
            }
        }
    }
    dependencies.retain(|dependency| {
        let id = dependency.package.id();
        if let Some(selected) = primary.get(&id)
            && selected.key != dependency.key
            && selected.source == dependency.source
        {
            if let Some(alias) = alias_key(dependency.key, &id.name) {
                aliases.entry(selected.key).or_default().push(alias);
            }
            false
        } else {
            true
        }
    });
    aliases
}

/// Adds ` (as <key>)` to the last line, when it is about `dependency`, so a candidate's line
/// names the key that picks it.
fn name_the_key(plan: &mut Plan, dependency: &Dependency<'_>) {
    if let Some(line) = plan
        .lines
        .last_mut()
        .filter(|line| line.package == dependency.package.id())
    {
        line.text = line
            .text
            .clone()
            .with("alias", Message::new(Id::AsKey).with("key", dependency.key));
    }
}

/// Plans the folder, build selection and lock record. Returns how the dependency stands against
/// `old` and whether a changed lock record comes from a different build selection.
///
/// # Panics
///
/// Never: the alias is recorded right after its package.
fn add_dependency(
    plan: &mut Plan,
    dependency: &Dependency<'_>,
    old: &Lock,
    state: &InstallState,
    is_used: bool,
) -> (Standing, bool) {
    let package = dependency.package;
    let id = package.id();
    let record = dependency
        .source
        .locked(&package.cksum, dependency.installed);
    let standing = old.standing(dependency.key, &id, &record);
    let installed_changed = standing == Standing::Same
        && old
            .packages()
            .get(&id)
            .is_some_and(|previous| previous.installed() != record.installed());
    let expected = dependency.installed.unwrap_or(&package.cksum);
    let present = state.present.get(&id);
    let writes = standing != Standing::Same
        || installed_changed
        || present.is_none_or(|folder| &folder.cksum != expected);
    let was = present
        .and_then(|folder| folder.profile.as_deref())
        .filter(|was| Some(*was) != dependency.profile);
    let folder_switched = was.is_some() && matches!(dependency.source, Location::Folder(_));
    let changed_candidate = is_used
        && state
            .linked
            .iter()
            .any(|linked| *linked != id && linked.name.name() == package.name.name());
    let text = match &standing {
        Standing::Changed { locked }
            if matches!(dependency.source, Location::Github { .. }) && !dependency.refreshed =>
        {
            let was = locked.version.to_string();
            Some(installed(dependency, Some(&was)))
        }
        Standing::Changed { locked } if !folder_switched => {
            Some(updated(dependency, &locked.version))
        }
        _ if writes => Some(installed(dependency, was)),
        _ if changed_candidate => Some(
            Message::new(Id::Switched)
                .with("package", package.name.to_string())
                .with("version", package.version.to_string()),
        ),
        _ => None,
    };
    if let Some(text) = text {
        plan.lines.push(Line {
            package: id.clone(),
            text,
        });
    }
    plan.packages.push((id.clone(), writes));
    if is_used {
        plan.used.push(Used {
            name: package.name.clone(),
            version: package.version.clone(),
            profile: dependency.profile.map(str::to_owned),
        });
    }
    let profile_changed = installed_changed
        || (folder_switched && matches!(&standing, Standing::Changed { locked } if locked == &id));
    plan.lock.insert(id.clone(), record);
    if let Some(alias) = alias_key(dependency.key, &package.name) {
        plan.lock
            .alias(alias, id)
            .expect("the package was recorded just above");
    }
    (standing, profile_changed)
}

fn alias_key(key: &str, name: &PackageName) -> Option<NonEmpty> {
    NonEmpty::new(key).filter(|_| key != name.to_string())
}

/// Each two of `sorted`, in package name order, that hold one package.
/// One problem per package that two or more dependencies hold, naming every key; `sorted` is
/// sorted by package name.
fn same_packages(sorted: &[&Dependency<'_>]) -> Vec<Problem> {
    let mut versions: BTreeMap<PackageVersion, Vec<&Dependency<'_>>> = BTreeMap::new();
    for dependency in sorted {
        versions
            .entry(dependency.package.id())
            .or_default()
            .push(dependency);
    }
    versions
        .into_iter()
        .filter(|(_, same)| same.len() > 1)
        .map(|(package, same)| {
            if same
                .iter()
                .any(|dependency| dependency.source != same[0].source)
            {
                Problem::Sources {
                    package,
                    sources: same
                        .iter()
                        .map(|dependency| {
                            let source = match dependency.source {
                                Location::Github { .. } => dependency.source.shown(),
                                _ => dependency
                                    .source
                                    .locked(&dependency.package.cksum, None)
                                    .source(),
                            };
                            (dependency.key.to_owned(), source)
                        })
                        .collect(),
                }
            } else {
                Problem::SamePackage {
                    package: package.name,
                    keys: same
                        .iter()
                        .map(|dependency| dependency.key.to_owned())
                        .collect(),
                }
            }
        })
        .collect()
}

/// `installed @manybyte/libnes 0.2.1, profile unrom`, with `(was nrom)` after a profile switch.
fn installed(dependency: &Dependency<'_>, was: Option<&str>) -> Message {
    let package = dependency.package;
    Message::new(Id::Installed)
        .with("package", package.name.to_string())
        .with("version", package.version.to_string())
        .with(
            "profile",
            dependency
                .profile
                .map(|profile| Message::new(Id::WithProfile).with("profile", profile)),
        )
        .with("was", was.map(|was| Message::new(Id::Was).with("was", was)))
        .with("alias", None::<Message>)
}

/// `updated @manybyte/libnes 0.2.1: ../libnes/libnes.pak changed`, with `0.2.0 → 0.2.1` when
/// the rebuilt file holds another version.
fn updated(dependency: &Dependency<'_>, was: &Version) -> Message {
    let package = dependency.package;
    let version: crate::message::Value = if *was == package.version {
        package.version.to_string().into()
    } else {
        Message::new(Id::VersionChange)
            .with("was", was.to_string())
            .with("version", package.version.to_string())
            .into()
    };
    match dependency.source {
        Location::Github {
            reference, is_tag, ..
        } => Message::new(Id::GithubUpdated)
            .with("package", package.name.to_string())
            .with("version", version)
            .with(
                "reference",
                (!is_tag)
                    .then(|| Message::new(Id::GithubBranch).with("branch", reference.as_str())),
            ),
        _ => Message::new(Id::Updated)
            .with("package", package.name.to_string())
            .with("version", version)
            .with("source", dependency.source.shown()),
    }
}

fn locked_problem(
    dependency: &Dependency<'_>,
    standing: &Standing,
    switched: bool,
) -> Option<Problem> {
    match standing {
        Standing::Same | Standing::Changed { .. } if switched => Some(Problem::ProfileChanged {
            key: dependency.key.to_owned(),
        }),
        Standing::Same => None,
        Standing::New => Some(Problem::NotLocked {
            key: dependency.key.to_owned(),
        }),
        Standing::Changed { locked } => Some(match dependency.source.path() {
            Some(path) => Problem::Changed { path: path.clone() },
            None => Problem::GithubChanged {
                key: dependency.key.to_owned(),
                source: dependency
                    .wants
                    .map_or_else(|| dependency.source.shown(), str::to_owned),
                version: locked.version.to_string(),
            },
        }),
    }
}

fn owner_warnings(sorted: &[&Dependency<'_>]) -> Vec<Message> {
    sorted
        .iter()
        .filter_map(|dependency| {
            let Location::Github { repo, .. } = dependency.source else {
                return None;
            };
            (repo.owner() != dependency.package.name.owner()).then(|| {
                Message::new(Id::GithubOwner)
                    .with("repo", repo.to_string())
                    .with("package", dependency.package.name.to_string())
                    .with("owner", repo.owner())
            })
        })
        .collect()
}

fn remove_unreached(
    plan: &mut Plan,
    sorted: &[&Dependency<'_>],
    old: &Lock,
    updated: &BTreeSet<&PackageName>,
    locked: bool,
    problems: &mut Vec<Problem>,
) {
    let reached: BTreeSet<&PackageName> = sorted.iter().map(|d| &d.package.name).collect();
    for id in old.packages().keys() {
        if plan.lock.packages().contains_key(id) {
            continue;
        }
        plan.removed.push(id.clone());
        if !reached.contains(&id.name) {
            if locked {
                problems.push(Problem::Unreached {
                    package: id.clone(),
                });
            }
            plan.unlinked.push(id.name.clone());
        }
        // A rebuilt file already reads as `updated`; any other package gone is a removal.
        if !updated.contains(&id.name) {
            let key = old
                .aliases()
                .iter()
                .find(|(_, aliased)| *aliased == id)
                .map_or_else(|| id.name.to_string(), |(alias, _)| alias.to_string());
            plan.lines.push(Line {
                text: Message::new(Id::Removed)
                    .with("key", key)
                    .with("package", id.name.to_string())
                    .with("version", id.version.to_string()),
                package: id.clone(),
            });
        }
    }
}
