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

//! GitHub install resolution, fetching only through the repository reader.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use pak_core::install::Package;
use pak_core::lock::{Lock, Locked, NonEmpty, Version};
use pak_core::manifest::{Dependency, GitPin, GithubRepo, Manifest, PackageName, Source};
use pak_core::message::{Id, Message};
use pak_core::pack::ArchivePath;
use pak_core::paks::Location;
use pak_core::resolve::{self, Known, Need, Origin, Outcome, Release};
use pak_core::tags::{self, Choice, Tag};

use crate::github::{Reader, missing};
use crate::output::Failure;

/// A resolved dependency and its archive, ready for the shared install planner.
#[derive(Clone)]
pub(super) struct Fetched {
    pub dependency: Dependency,
    pub location: Location,
    pub package: Package,
}

/// Every fetched GitHub package, including dependencies and unused candidates.
pub(super) struct Resolved {
    pub packages: Vec<Fetched>,
    pub uses: Vec<String>,
    pub warnings: Vec<Message>,
    pub accepted_conflicts: Vec<PackageName>,
}

struct Repository {
    tags: Vec<Tag>,
}

struct Session<'a> {
    reader: &'a Reader,
    repositories: BTreeMap<GithubRepo, Repository>,
    selected: BTreeMap<(GithubRepo, semver::Version), Location>,
    manifests: BTreeMap<(GithubRepo, String), Manifest>,
    allow_fsnames: bool,
    warnings: Vec<Message>,
    root: Option<&'a Path>,
    overrides: &'a [Dependency],
    fixed: BTreeMap<Origin, Fetched>,
    pending: Vec<Origin>,
    lock: Option<&'a Lock>,
    refresh: Option<&'a BTreeSet<String>>,
}

impl<'a> Session<'a> {
    fn new(reader: &'a Reader, allow_fsnames: bool) -> Self {
        Self {
            reader,
            repositories: BTreeMap::new(),
            selected: BTreeMap::new(),
            manifests: BTreeMap::new(),
            allow_fsnames,
            warnings: Vec::new(),
            root: None,
            overrides: &[],
            fixed: BTreeMap::new(),
            pending: Vec::new(),
            lock: None,
            refresh: None,
        }
    }

    fn tags(&mut self, repo: &GithubRepo, known: &mut Known) -> Result<(), Failure> {
        if let std::collections::btree_map::Entry::Vacant(entry) =
            self.repositories.entry(repo.clone())
        {
            let refs = self.reader.refs(repo)?;
            entry.insert(Repository {
                tags: tags::version_tags(&refs),
            });
        }
        known.add_tags(repo.clone(), &self.repositories[repo].tags);
        Ok(())
    }

    fn manifest(&mut self, location: &Location) -> Result<Manifest, Failure> {
        let Location::Github { repo, rev, .. } = location else {
            unreachable!("GitHub resolution supplies a GitHub location")
        };
        let key = (repo.clone(), rev.to_string());
        if let Some(manifest) = self.manifests.get(&key) {
            return Ok(manifest.clone());
        }
        let manifest = self.reader.manifest(location)?;
        self.manifests.insert(key, manifest.clone());
        Ok(manifest)
    }

    fn archive(&mut self, dependency: Dependency, location: Location) -> Result<Fetched, Failure> {
        let manifest = self.manifest(&location)?;
        let Location::Github {
            repo,
            rev,
            reference,
            is_tag,
            ..
        } = &location
        else {
            unreachable!("GitHub resolution supplies a GitHub location")
        };
        let name = manifest
            .name
            .as_ref()
            .expect("the repository manifest was checked");
        let file = ArchivePath::parse(&format!("{}.pak", name.name()))
            .expect("a package name makes a plain filename");
        let bytes = self
            .reader
            .file(repo, rev.as_str(), &file)?
            .ok_or_else(|| {
                missing(&location, file.as_str())
                    .resolve(Message::new(Id::GithubPack).with("file", file.to_string()))
            })?;
        let (mut package, warnings) = super::read_archive(
            &bytes,
            &format!("github:{repo}#{reference}"),
            self.allow_fsnames,
        )?;
        self.warnings.extend(warnings.into_iter().map(|warning| {
            Message::new(Id::InFile)
                .with("file", location.shown())
                .with("problem", warning)
        }));
        if package.manifest.name != manifest.name || package.manifest.version != manifest.version {
            return Err(Failure::new(
                Message::new(Id::GithubArchiveMismatch).with("file", file.to_string()),
            ));
        }
        if !is_tag {
            package.version = Version::Commit(rev.to_string());
        }
        Ok(Fetched {
            dependency,
            location,
            package,
        })
    }

    fn release(
        &mut self,
        repo: &GithubRepo,
        version: &semver::Version,
    ) -> Result<Manifest, Failure> {
        let key = (repo.clone(), version.clone());
        if let std::collections::btree_map::Entry::Vacant(entry) = self.selected.entry(key.clone())
        {
            let tag = self.repositories[repo]
                .tags
                .iter()
                .find(|tag| tag.version == *version)
                .expect("the resolver chose an advertised tag");
            let location = Location::Github {
                repo: repo.clone(),
                rev: nonempty(&tag.commit),
                reference: tag.name.clone(),
                is_tag: true,
                fallback: false,
            };
            entry.insert(location);
        }
        self.manifest(&self.selected[&key].clone())
    }
}

fn nonempty(text: &str) -> NonEmpty {
    NonEmpty::new(text).expect("repository refs were checked for nonempty commits")
}

/// Reads just the named archive; its dependencies are resolved with all project roots later.
pub(super) fn named(
    dependency: Dependency,
    reader: &Reader,
    allow_fsnames: bool,
) -> Result<Fetched, Failure> {
    let Source::Github { repo, pin } = &dependency.source else {
        unreachable!("a named GitHub argument has a GitHub source")
    };
    let (location, _) = reader.select(repo, pin.as_ref())?;
    Session::new(reader, allow_fsnames).archive(dependency, location)
}

fn failure(error: &resolve::Error) -> Failure {
    resolve::failure(error).into()
}

/// Resolves the project's GitHub graph, retaining eligible lock entries except those refreshed.
pub(super) fn read_all(
    root: &Path,
    local: Vec<(Fetched, Vec<Message>)>,
    project: &Manifest,
    lock: Option<&Lock>,
    refresh: Option<&BTreeSet<String>>,
    reader: &Reader,
    options: super::Options,
) -> Result<Resolved, Failure> {
    let mut session = Session::new(reader, options.allow_fsnames);
    session.root = Some(root);
    session.overrides = &project.overrides;
    session.lock = lock;
    session.refresh = refresh;
    let Prepared {
        mut normalized,
        mut known,
        retained,
    } = session.prepare(project, lock, refresh, local)?;
    let choice = session.choose(
        &mut normalized,
        &retained,
        &mut known,
        options.allow_version_conflict,
    )?;
    let mut resolved = session.finish(project, lock, &choice)?;
    resolved.warnings.extend(session.warnings);
    resolved.accepted_conflicts = normalized
        .allow_conflicts
        .into_iter()
        .filter(|name| !project.allow_conflicts.contains(name))
        .collect();
    Ok(resolved)
}

struct Prepared {
    normalized: Manifest,
    known: Known,
    retained: Lock,
}

impl Session<'_> {
    fn prepare(
        &mut self,
        project: &Manifest,
        lock: Option<&Lock>,
        refresh: Option<&BTreeSet<String>>,
        local: Vec<(Fetched, Vec<Message>)>,
    ) -> Result<Prepared, Failure> {
        let mut normalized = project.clone();
        let (mut known, retained) = self.retained(lock, refresh);
        for (fetched, warnings) in local {
            self.warnings.extend(warnings.into_iter().map(|warning| {
                Message::new(Id::InFile)
                    .with("file", fetched.location.shown())
                    .with("problem", warning)
            }));
            self.register(fetched, &mut known);
        }
        for dependency in &mut normalized.dependencies {
            let Source::Github { repo, .. } = &dependency.source else {
                continue;
            };
            let previous = lock
                .and_then(|lock| Some((lock.dependency(&dependency.key)?, lock)))
                .and_then(|(id, lock)| Some((id, lock.packages().get(id)?)))
                .filter(
                    |(_, record)| matches!(record, Locked::Github { repo: old, .. } if old == repo),
                )
                .filter(|_| refresh.is_none_or(|keys| !keys.contains(dependency.key.as_str())));
            if let Some(location) = self.normalize(dependency, previous, &mut known)? {
                let fetched = self.archive(dependency.clone(), location)?;
                self.register(fetched, &mut known);
            }
        }
        for (repo, repository) in &self.repositories {
            known.add_tags(repo.clone(), &repository.tags);
        }
        self.expand(&mut known)?;
        Ok(Prepared {
            normalized,
            known,
            retained,
        })
    }

    fn choose(
        &mut self,
        normalized: &mut Manifest,
        retained: &Lock,
        known: &mut Known,
        allow_version_conflict: bool,
    ) -> Result<resolve::Choice, Failure> {
        let choice = loop {
            let chosen = if allow_version_conflict {
                resolve::choose_allowing_conflicts(normalized, Some(retained), known)
            } else {
                resolve::choose(normalized, Some(retained), known)
            };
            let outcome = match chosen {
                Ok(outcome) => outcome,
                Err(error) => {
                    if let Some(resolve::Problem::SamePackage { keys }) = error
                        .problems()
                        .iter()
                        .find(|problem| matches!(problem, resolve::Problem::SamePackage { .. }))
                        && let Some((key, _)) = keys.first()
                        && !normalized.uses.contains(key)
                    {
                        // Resolve candidates separately; the install planner first checks folder collisions.
                        normalized.uses.push(key.clone());
                        continue;
                    }
                    let missing: Vec<_> = self
                        .selected
                        .keys()
                        .map(|(repo, _)| repo.clone())
                        .filter(|repo| !self.repositories.contains_key(repo))
                        .collect::<BTreeSet<_>>()
                        .into_iter()
                        .collect();
                    if missing.is_empty() {
                        return Err(failure(&error));
                    }
                    for repo in missing {
                        self.tags(&repo, known)?;
                    }
                    continue;
                }
            };
            match outcome {
                Outcome::Chosen(choice) => break choice,
                Outcome::Need(needs) => {
                    for need in needs {
                        match need {
                            Need::Versions(Origin::Github(repo)) => self.tags(&repo, known)?,
                            Need::Name(Origin::Github(repo), version) => {
                                let manifest = self.release(&repo, &version)?;
                                known.add_name(
                                    Origin::Github(repo),
                                    manifest.name.expect("a fetched manifest has a name"),
                                );
                            }
                            Need::Release(Origin::Github(repo), version) => {
                                let manifest = self.release(&repo, &version)?;
                                let mut dependencies = manifest.dependencies;
                                self.dependencies(&mut dependencies, None, known)?;
                                self.expand(known)?;
                                known.add_release(
                                    Origin::Github(repo),
                                    version,
                                    Release {
                                        name: manifest.name.expect("a fetched manifest has a name"),
                                        dependencies,
                                        has_overrides: !manifest.overrides.is_empty(),
                                    },
                                );
                            }
                            Need::Versions(origin @ Origin::Fixed(_)) => {
                                self.read_override(&origin, &mut normalized.overrides, known)?;
                            }
                            Need::Name(Origin::Fixed(_), _)
                            | Need::Release(Origin::Fixed(_), _) => {
                                unreachable!("registering fixed sources supplies their release")
                            }
                            Need::Versions(Origin::Registry(name))
                            | Need::Name(Origin::Registry(name), _)
                            | Need::Release(Origin::Registry(name), _) => {
                                return Err(Failure::new(
                                    Message::new(Id::LocalOnly).with("source", name.to_string()),
                                ));
                            }
                        }
                    }
                }
            }
        };
        Ok(choice)
    }

    fn finish(
        &mut self,
        project: &Manifest,
        lock: Option<&Lock>,
        choice: &resolve::Choice,
    ) -> Result<Resolved, Failure> {
        let mut packages = Vec::new();
        let mut uses = project.uses.clone();
        let mut covered = BTreeSet::new();
        for dependency in &project.dependencies {
            let Some((origin, version)) = choice.keys.get(&dependency.key) else {
                continue;
            };
            covered.insert((origin.clone(), version.clone()));
            let mut dependency = dependency.clone();
            if let Some(profile) = choice.override_profile(project, origin, version) {
                dependency.profile = Some(profile.to_owned());
            }
            packages.push(self.fetched(origin, version, dependency)?);
        }
        for (origin, chosen) in choice.packages.iter().chain(
            choice
                .beside
                .iter()
                .map(|(origin, chosen)| (origin, chosen)),
        ) {
            if !covered.insert((origin.clone(), chosen.version.clone())) {
                continue;
            }
            let key = if choice.packages.get(origin) == Some(chosen) {
                chosen.name.to_string()
            } else {
                format!("{}@{}", chosen.name, chosen.version)
            };
            if choice.packages.get(origin) == Some(chosen) {
                uses.push(key.clone());
            }
            let dependency = match origin {
                Origin::Github(repo) => Dependency {
                    key,
                    source: Source::Github {
                        repo: repo.clone(),
                        pin: Some(GitPin::Requirement(
                            semver::VersionReq::parse(&format!("={}", chosen.version))
                                .expect("an exact version is a requirement"),
                        )),
                    },
                    profile: None,
                },
                Origin::Fixed(_) => {
                    let mut dependency = self.fixed[origin].dependency.clone();
                    dependency.key = key;
                    dependency
                }
                Origin::Registry(_) => unreachable!("registry downloads are not available"),
            };
            packages.push(self.fetched(origin, &chosen.version, dependency)?);
        }
        for fetched in &packages {
            if let Some((id, record)) = lock
                .and_then(|lock| Some((lock.dependency(&fetched.dependency.key)?, lock)))
                .and_then(|(id, lock)| Some((id, lock.packages().get(id)?)))
                && id == &fetched.package.id()
                && let (
                    Locked::Github {
                        repo: old_repo,
                        rev: old_rev,
                        cksum,
                        ..
                    },
                    Location::Github { repo, rev, .. },
                ) = (record, &fetched.location)
                && old_repo == repo
                && old_rev == rev
                && cksum != &fetched.package.cksum
            {
                return Err(Failure::new(
                    Message::new(Id::GithubChanged)
                        .with("repo", repo.to_string())
                        .with("commit", rev.to_string()),
                ));
            }
        }
        Ok(Resolved {
            packages,
            uses,
            accepted_conflicts: Vec::new(),
            warnings: choice
                .warnings
                .iter()
                .map(pak_core::message::ToMessage::to_message)
                .collect(),
        })
    }
}

impl Session<'_> {
    fn read_override(
        &mut self,
        origin: &Origin,
        overrides: &mut [Dependency],
        known: &mut Known,
    ) -> Result<(), Failure> {
        let Some(entry) = overrides
            .iter_mut()
            .find(|entry| known.origin(&entry.source) == *origin)
        else {
            unreachable!("only an override can request an unregistered fixed source");
        };
        let location = match &entry.source {
            Source::File { path } => Location::File(path.clone()),
            Source::Path { path, .. } => Location::Folder(path.clone()),
            Source::Github { repo, .. } => {
                let previous =
                    self.lock
                        .into_iter()
                        .flat_map(Lock::packages)
                        .find(|(id, record)| {
                            id.name.to_string() == entry.key
                                && matches!(record, Locked::Github { repo: old, .. } if old == repo)
                        });
                let Some(location) = self.normalize(entry, previous, known)? else {
                    if let Source::Github { repo, .. } = &entry.source {
                        self.tags(repo, known)?;
                    }
                    return Ok(());
                };
                let fetched = self.archive(entry.clone(), location)?;
                self.register(fetched, known);
                return self.expand(known);
            }
            Source::Registry { .. } => unreachable!("registry overrides have a registry origin"),
        };
        let (package, warnings) = super::read_local_with_names(
            self.root.expect("graph reads have a project root"),
            &location,
            None,
            self.allow_fsnames,
        )?;
        self.warnings.extend(warnings);
        self.register(
            Fetched {
                dependency: entry.clone(),
                location,
                package,
            },
            known,
        );
        self.expand(known)
    }

    fn register(&mut self, fetched: Fetched, known: &mut Known) {
        let version = fetched
            .package
            .manifest
            .version
            .clone()
            .expect("read packages have versions");
        let origin = known.add_fixed(
            &fetched.dependency.source,
            version,
            Release {
                name: fetched.package.name.clone(),
                dependencies: fetched.package.manifest.dependencies.clone(),
                has_overrides: !fetched.package.manifest.overrides.is_empty(),
            },
        );
        if let std::collections::btree_map::Entry::Vacant(entry) = self.fixed.entry(origin.clone())
        {
            self.pending.push(origin);
            entry.insert(fetched);
        }
    }

    fn expand(&mut self, known: &mut Known) -> Result<(), Failure> {
        while let Some(origin) = self.pending.pop() {
            let fetched = self.fixed[&origin].clone();
            if self.overrides.iter().any(|entry| {
                entry.key == fetched.package.name.to_string()
                    && known.origin(&entry.source) != origin
            }) {
                continue;
            }
            let mut dependencies = fetched.package.manifest.dependencies.clone();
            let base = match &fetched.location {
                Location::Folder(path) => Some(PathBuf::from(path.as_str())),
                Location::File(path) => Path::new(path.as_str()).parent().map(Path::to_path_buf),
                Location::Github { .. } => None,
            };
            self.dependencies(&mut dependencies, base.as_deref(), known)?;
            known.add_release(
                origin,
                fetched
                    .package
                    .manifest
                    .version
                    .clone()
                    .expect("read package version"),
                Release {
                    name: fetched.package.name,
                    dependencies,
                    has_overrides: !fetched.package.manifest.overrides.is_empty(),
                },
            );
        }
        Ok(())
    }

    fn dependencies(
        &mut self,
        dependencies: &mut [Dependency],
        base: Option<&Path>,
        known: &mut Known,
    ) -> Result<(), Failure> {
        for dependency in dependencies {
            if let Source::Path { name, .. } = &dependency.source
                && self
                    .overrides
                    .iter()
                    .any(|entry| entry.key == name.to_string())
            {
                continue;
            }
            match &mut dependency.source {
                Source::File { path } | Source::Path { path, .. } => {
                    if let Some(base) = base {
                        let mut relative = PathBuf::new();
                        for part in base.join(path.as_str()).components() {
                            match part {
                                Component::CurDir => {}
                                Component::ParentDir
                                    if relative.file_name().is_some_and(|name| name != "..") =>
                                {
                                    relative.pop();
                                }
                                part => relative.push(part.as_os_str()),
                            }
                        }
                        if relative.as_os_str().is_empty() {
                            relative.push(".");
                        }
                        *path = pak_core::manifest::DependencyPath::parse(
                            &relative.to_string_lossy().replace('\\', "/"),
                        )
                        .expect("joining relative dependency paths stays relative");
                    }
                }
                Source::Registry { .. } | Source::Github { .. } => {}
            }
            let location =
                match &dependency.source {
                    Source::Github { repo, .. } => {
                        let previous = self.lock.into_iter().flat_map(Lock::packages).find(
                            |(id, record)| {
                                matches!(record, Locked::Github { repo: old, .. } if old == repo)
                                    && id.version.release().is_none()
                                    && self.refresh.is_none_or(|keys| {
                                        !keys.contains(&dependency.key)
                                            && !keys.contains(&id.name.to_string())
                                    })
                            },
                        );
                        self.normalize(dependency, previous, known)?
                    }
                    Source::File { path } => Some(Location::File(path.clone())),
                    Source::Path { path, .. } => Some(Location::Folder(path.clone())),
                    Source::Registry { .. } => None,
                };
            if let Some(location) = location {
                let fetched = if let Location::Github { .. } = location {
                    self.archive(dependency.clone(), location)?
                } else {
                    let (package, warnings) = super::read_local_with_names(
                        self.root.expect("graph reads have a project root"),
                        &location,
                        dependency.profile.as_deref(),
                        self.allow_fsnames,
                    )?;
                    self.warnings.extend(warnings);
                    Fetched {
                        dependency: dependency.clone(),
                        location,
                        package,
                    }
                };
                self.register(fetched, known);
            }
        }
        Ok(())
    }

    fn fetched(
        &mut self,
        origin: &Origin,
        version: &semver::Version,
        dependency: Dependency,
    ) -> Result<Fetched, Failure> {
        match origin {
            Origin::Github(repo) => self.archive(
                dependency,
                self.selected[&(repo.clone(), version.clone())].clone(),
            ),
            Origin::Fixed(_) => {
                let mut fetched = self.fixed[origin].clone();
                if self
                    .overrides
                    .iter()
                    .any(|entry| entry.key == fetched.package.name.to_string())
                    && let Location::Folder(_) = &fetched.location
                    && let Some(profile) = &dependency.profile
                {
                    let (package, warnings) = super::read_local_with_names(
                        self.root.expect("graph reads have a project root"),
                        &fetched.location,
                        Some(profile),
                        self.allow_fsnames,
                    )?;
                    fetched.package = package;
                    self.warnings.extend(warnings);
                }
                fetched.dependency = dependency;
                Ok(fetched)
            }
            Origin::Registry(_) => unreachable!("registry downloads are not available"),
        }
    }

    fn normalize(
        &mut self,
        dependency: &mut Dependency,
        previous: Option<(&pak_core::lock::PackageVersion, &Locked)>,
        known: &mut Known,
    ) -> Result<Option<Location>, Failure> {
        let Source::Github { repo, pin } = &mut dependency.source else {
            return Ok(None);
        };
        if let Some((id, Locked::Github { rev, .. })) = previous
            && id.version.release().is_none()
            && let Some(GitPin::Rev(reference)) = pin
        {
            return Ok(Some(Location::Github {
                repo: repo.clone(),
                rev: rev.clone(),
                reference: reference.clone(),
                is_tag: false,
                fallback: false,
            }));
        }
        if matches!(pin, Some(GitPin::Requirement(_))) {
            return Ok(None);
        }
        let mut use_tags = |pin: &mut Option<GitPin>| {
            if self.overrides.is_empty() {
                *pin = Some(GitPin::Requirement(semver::VersionReq::STAR));
            } else {
                known.use_unpinned_tags(repo.clone());
            }
        };
        if pin.is_none() && previous.is_some_and(|(id, _)| id.version.release().is_some()) {
            use_tags(pin);
            return Ok(None);
        }
        let mut refs = self.reader.refs(repo)?;
        if let Some(GitPin::Rev(revision)) = pin.as_ref()
            && (4..=40).contains(&revision.len())
            && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
            && tags::choose(repo, &refs, pin.as_ref()).is_err_and(|error| {
                error
                    .problems()
                    .iter()
                    .any(|problem| matches!(problem, tags::Problem::UnknownRev { .. }))
            })
            && let Some(commit) = self.reader.commit(repo, revision)?
        {
            refs.commits.insert(commit);
        }
        let location = match tags::choose(repo, &refs, pin.as_ref())
            .map_err(|error| Failure::many(error.messages()))?
        {
            Choice::Versions(tags) => {
                self.repositories.insert(repo.clone(), Repository { tags });
                use_tags(pin);
                return Ok(None);
            }
            Choice::DefaultBranch { branch, commit } => Location::Github {
                repo: repo.clone(),
                rev: nonempty(&commit),
                reference: branch,
                is_tag: false,
                fallback: true,
            },
            Choice::Rev { reference, commit } => Location::Github {
                repo: repo.clone(),
                rev: nonempty(&commit),
                reference,
                is_tag: false,
                fallback: false,
            },
        };
        Ok(Some(location))
    }
}

impl Session<'_> {
    fn retained(
        &mut self,
        lock: Option<&Lock>,
        refresh: Option<&BTreeSet<String>>,
    ) -> (Known, Lock) {
        let mut retained = Lock::default();
        let mut versions: BTreeMap<GithubRepo, Vec<semver::Version>> = BTreeMap::new();
        if let Some(lock) = lock {
            for (id, record) in lock.packages() {
                let refreshed = refresh.is_some_and(|keys| {
                    keys.iter()
                        .any(|key| lock.dependency(key) == Some(id) || *key == id.name.to_string())
                });
                if refreshed {
                    continue;
                }
                retained.insert(id.clone(), record.clone());
                if let Locked::Github { repo, rev, .. } = record
                    && let Some(version) = id.version.release()
                {
                    versions
                        .entry(repo.clone())
                        .or_default()
                        .push(version.clone());
                    self.selected.insert(
                        (repo.clone(), version.clone()),
                        Location::Github {
                            repo: repo.clone(),
                            rev: rev.clone(),
                            reference: format!("v{version}"),
                            is_tag: true,
                            fallback: false,
                        },
                    );
                }
            }
        }
        let mut known = Known::default();
        for (repo, versions) in versions {
            known.add_versions(Origin::Github(repo), versions, Vec::new());
        }
        (known, retained)
    }
}
