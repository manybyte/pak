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

//! The requirements leading from a project to each installed copy of a package.

use std::collections::{BTreeMap, BTreeSet};

use crate::lock::{Lock, Locked, PackageVersion};
use crate::manifest::{Dependency, Manifest, Source};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};
use crate::problems::Failure;

use crate::resolve::{self, Known, Origin, Outcome, Release};
use crate::shown::Shown;

/// Why the project's requirements cannot explain the requested package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The package or dependency key requested.
    pub package: String,
    /// Whether it is absent from the project or needs installing.
    pub kind: Problem,
}

/// What prevents an explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// No chain from the project reaches the package.
    NotDependency,
    /// A requirement has no installed, locked copy.
    NotInstalled,
}

impl ToMessage for Error {
    fn to_message(&self) -> Message {
        Message::new(match self.kind {
            Problem::NotDependency => Id::NotDependency,
            Problem::NotInstalled => Id::NotInstalled,
        })
        .with("package", Shown(&self.package))
    }
}

impl Error {
    /// The command that adds or installs the package.
    #[must_use]
    pub fn resolve(&self) -> Message {
        match self.kind {
            Problem::NotDependency => {
                Message::new(Id::InstallPackage).with("package", Shown(&self.package))
            }
            Problem::NotInstalled => Message::new(Id::RunInstall),
        }
    }

    /// How it reads: the problem, then the command that fixes it.
    #[must_use]
    pub fn failure(&self) -> Failure {
        Failure::new(self.to_message()).resolve(self.resolve())
    }
}

display_as_message!(Error);
impl std::error::Error for Error {}

/// Reports every simple chain to `package`, accepting a direct dependency key or full name.
///
/// The resolver chooses only among locked releases; no new versions or sources are fetched.
/// Each candidate's chains use the build that would link that candidate.
///
/// # Errors
///
/// Returns a missing dependency or an installation that cannot satisfy the project.
pub fn explain(
    project: &Manifest,
    lock: &Lock,
    manifests: &BTreeMap<PackageVersion, Manifest>,
    package: &str,
) -> Result<Vec<Message>, Error> {
    let error = |kind| Error {
        package: package.to_owned(),
        kind,
    };
    let key = project.dependencies.iter().find(|dep| dep.key == package);
    let targets: BTreeSet<_> = if let Some(dependency) = key {
        BTreeSet::from([lock
            .dependency(&dependency.key)
            .ok_or_else(|| error(Problem::NotInstalled))?])
    } else {
        lock.packages()
            .keys()
            .filter(|id| id.name.to_string() == package)
            .collect()
    };
    if targets.is_empty() {
        return Err(error(Problem::NotDependency));
    }

    let mut known = known(lock, manifests);
    add_overrides(&mut known, project, lock, manifests);
    explain_chains(project, lock, manifests, &known, &targets).or_else(|kind| {
        targets
            .iter()
            .find_map(|id| {
                let record = override_record(project, lock, id)?;
                Some(vec![
                    Message::new(Id::Overridden)
                        .with("package", id.name.to_string())
                        .with("version", id.version.to_string())
                        .with("source", Shown(&record.source())),
                ])
            })
            .ok_or_else(|| error(kind))
    })
}

fn explain_chains(
    project: &Manifest,
    lock: &Lock,
    manifests: &BTreeMap<PackageVersion, Manifest>,
    known: &Known,
    targets: &BTreeSet<&PackageVersion>,
) -> Result<Vec<Message>, Problem> {
    let mut lines = Vec::new();
    for dependency in &project.dependencies {
        let id = lock
            .dependency(&dependency.key)
            .ok_or(Problem::NotInstalled)?;
        let chosen =
            chosen_for(project, lock, known, &dependency.key).ok_or(Problem::NotInstalled)?;
        let mut pending = vec![(dependency, id.clone(), Vec::new(), BTreeSet::new())];
        while let Some((dependency, id, mut chain, mut seen)) = pending.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let manifest = manifests.get(&id).ok_or(Problem::NotInstalled)?;
            chain.push(requirement(
                dependency,
                &id,
                override_record(project, lock, &id),
            ));
            if targets.contains(&id) {
                lines.push(
                    Message::new(Id::Required).with("chain", Value::list(chain, Join::Arrow)),
                );
                continue;
            }
            for dependency in manifest.dependencies.iter().rev() {
                let replacement = known.source_name(&dependency.source).and_then(|name| {
                    project
                        .overrides
                        .iter()
                        .find(|entry| entry.key == name.to_string())
                });
                let next = selected(replacement.unwrap_or(dependency), lock, &chosen)
                    .ok_or(Problem::NotInstalled)?;
                pending.push((dependency, next, chain.clone(), seen.clone()));
            }
        }
    }
    if lines.is_empty() {
        return Err(Problem::NotDependency);
    }
    Ok(lines)
}

pub(crate) fn chosen_for(
    project: &Manifest,
    lock: &Lock,
    known: &Known,
    key: &str,
) -> Option<BTreeMap<Origin, PackageVersion>> {
    let mut candidates = Vec::new();
    let mut replacements = BTreeMap::new();
    for dependency in &project.dependencies {
        if let Some(id) = lock.dependency(&dependency.key) {
            if override_record(project, lock, id).is_some() {
                let representative = replacements.entry(id).or_insert(&dependency.key);
                if project.uses.contains(&dependency.key) && !project.uses.contains(representative)
                {
                    *representative = &dependency.key;
                }
            } else {
                candidates.push((dependency.key.as_str(), &id.name));
            }
        }
    }
    candidates.extend(
        replacements
            .iter()
            .map(|(id, key)| (key.as_str(), &id.name)),
    );
    let key = lock
        .dependency(key)
        .and_then(|id| replacements.get(id))
        .map_or(key, |representative| representative.as_str());
    let swaps = resolve::candidate_swaps(candidates, &project.uses).ok()?;
    let mut build = project.clone();
    if let Some((picked, candidate)) = swaps.iter().find(|(_, candidate)| *candidate == key) {
        build.uses.retain(|key| key != picked);
        build.uses.push((*candidate).to_owned());
    }
    let Outcome::Chosen(choice) = resolve::choose(&build, Some(lock), known).ok()? else {
        return None;
    };
    let chosen = choice
        .packages
        .into_iter()
        .map(|(origin, chosen)| {
            (
                origin,
                PackageVersion {
                    name: chosen.name,
                    version: chosen.version.into(),
                },
            )
        })
        .collect();
    Some(chosen)
}

fn origin(id: &PackageVersion, record: &Locked) -> Option<Origin> {
    match record {
        Locked::Registry { .. } => Some(Origin::Registry(id.name.clone())),
        Locked::Github { repo, .. } => Some(Origin::Github(repo.clone())),
        Locked::File { .. } | Locked::Path { .. } => None,
    }
}

pub(crate) fn known(lock: &Lock, manifests: &BTreeMap<PackageVersion, Manifest>) -> Known {
    let mut known = Known::default();
    let mut versions: BTreeMap<Origin, Vec<semver::Version>> = BTreeMap::new();
    for (id, record) in lock.packages() {
        if let Some(origin) = origin(id, record)
            && let Some(version) = id.version.release()
            && let Some(manifest) = manifests.get(id)
        {
            versions
                .entry(origin.clone())
                .or_default()
                .push(version.clone());
            known.add_release(
                origin,
                version.clone(),
                Release {
                    name: id.name.clone(),
                    dependencies: manifest.dependencies.clone(),
                    has_overrides: false,
                },
            );
        }
    }
    for (origin, versions) in versions {
        known.add_versions(origin, versions, Vec::new());
    }
    known
}

fn add_overrides(
    known: &mut Known,
    project: &Manifest,
    lock: &Lock,
    manifests: &BTreeMap<PackageVersion, Manifest>,
) {
    if project.overrides.is_empty() {
        return;
    }
    for entry in &project.overrides {
        for (id, record) in lock.packages() {
            if entry.key == id.name.to_string() && matches_source(&entry.source, id, record) {
                add_fixed(known, &entry.source, id, manifests);
            }
        }
    }
    for dependency in &project.dependencies {
        let Some(id) = lock.dependency(&dependency.key) else {
            continue;
        };
        if override_record(project, lock, id).is_some() {
            // A direct alias preserves the original source's identity after replacement.
            known.add_name(known.origin(&dependency.source), id.name.clone());
        } else if lock
            .packages()
            .get(id)
            .is_some_and(|record| matches_source(&dependency.source, id, record))
        {
            add_fixed(known, &dependency.source, id, manifests);
        }
    }
}

fn add_fixed(
    known: &mut Known,
    source: &Source,
    id: &PackageVersion,
    manifests: &BTreeMap<PackageVersion, Manifest>,
) {
    if matches!(known.origin(source), Origin::Fixed(_))
        && let Some(manifest) = manifests.get(id)
        && let Some(version) = &manifest.version
    {
        known.add_fixed(
            source,
            version.clone(),
            Release {
                name: id.name.clone(),
                dependencies: manifest.dependencies.clone(),
                has_overrides: !manifest.overrides.is_empty(),
            },
        );
    }
}

fn override_record<'a>(
    project: &Manifest,
    lock: &'a Lock,
    id: &PackageVersion,
) -> Option<&'a Locked> {
    let record = lock.packages().get(id)?;
    project
        .overrides
        .iter()
        .any(|entry| entry.key == id.name.to_string() && matches_source(&entry.source, id, record))
        .then_some(record)
}

fn matches_source(source: &Source, id: &PackageVersion, record: &Locked) -> bool {
    match (source, record) {
        (Source::Registry { name, .. }, Locked::Registry { .. }) => name == &id.name,
        (Source::Github { repo, .. }, Locked::Github { repo: other, .. }) => repo == other,
        (Source::File { path }, Locked::File { path: other, .. })
        | (Source::Path { path, .. }, Locked::Path { path: other, .. }) => path == other,
        _ => false,
    }
}

pub(crate) fn selected(
    dependency: &Dependency,
    lock: &Lock,
    chosen: &BTreeMap<Origin, PackageVersion>,
) -> Option<PackageVersion> {
    let matching: Vec<_> = lock
        .packages()
        .iter()
        .filter(|(id, record)| matches_source(&dependency.source, id, record))
        .collect();
    let &(id, record) = matching.first()?;
    if let Some(origin) = origin(id, record) {
        if let Some(id) = chosen.get(&origin).or_else(|| {
            chosen
                .values()
                .find(|chosen| chosen.name.name() == id.name.name())
        }) {
            return Some(id.clone());
        }
    }
    (matching.len() == 1).then(|| id.clone())
}

fn requirement(
    dependency: &Dependency,
    id: &PackageVersion,
    overridden: Option<&Locked>,
) -> Message {
    let source = dependency
        .source
        .github_written()
        .unwrap_or_else(|| match &dependency.source {
            Source::Registry { name, requirement } => format!("{name}@{requirement}"),
            Source::File { path } => format!("file:{path}"),
            Source::Path { path, .. } => format!("path:{path}"),
            Source::Github { .. } => unreachable!("github_written handles every GitHub source"),
        });
    Message::new(Id::Requirement)
        .with("key", Shown(&dependency.key))
        .with("requirement", Shown(&source))
        .with("package", id.name.to_string())
        .with("version", id.version.to_string())
        .with(
            "overridden",
            overridden.map(|record| {
                Message::new(Id::OverrideSource).with("source", Shown(&record.source()))
            }),
        )
}
