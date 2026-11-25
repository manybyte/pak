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

//! The lockfile, `pak.lock`: each resolved package once with its source and checksum, and what
//! each alias resolved to. Reads its text into checked fields and writes it back.
//!
//! Every field is critical. A field this client doesn't know is a problem, never skipped as the
//! manifest skips one, since installing from a lockfile read in part installs something else.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::{Map, Value};

use crate::fields::{self, Explain, FieldProblem, Fields, Shape, join};
use crate::manifest::{
    DependencyPath, FILE_SOURCE, GITHUB_SOURCE, GithubRepo, NameError, PackageName, PathError,
    split_at_version,
};
use crate::message::{Id, Message};
use crate::pack::Cksum;
use crate::problems::Failure;

/// The lockfile's name, at the project root beside `.pak.json`.
pub const FILE_NAME: &str = "pak.lock";

/// The `lockVersion` this client reads and writes.
const VERSION: u64 = 1;

const REGISTRY_SOURCE: &str = "registry";
const PATH_SOURCE: &str = "path:";

/// The fields of a locked package, in the order they are written.
const LOCKED_FIELDS: [&str; 5] = ["source", "cksum", "installed", "git", "rev"];

/// Every problem that stopped a lockfile from being read: each broken field in the order it
/// appears, then each field this client doesn't know.
pub type Error = crate::problems::Problems<Problem>;

/// One field that breaks a rule of the lockfile.
pub type Problem = FieldProblem<ProblemKind>;

/// Reads `pak.lock` text.
///
/// # Errors
///
/// Returns every problem found, each naming its field.
pub fn parse(text: &str) -> Result<Lock, Error> {
    let root = fields::root(
        text,
        "lockVersion",
        VERSION,
        ProblemKind::UnsupportedVersion,
    )?;
    let mut fields = Fields::default();
    let lock = fields.lock(&root);
    let mut problems = fields.problems;
    problems.extend(
        fields
            .unknown
            .iter()
            .map(|field| Problem::new(field, ProblemKind::UnknownField)),
    );
    Error::unless_empty(problems)?;
    Ok(lock)
}

/// How `error` reads: pak writes `pak.lock` itself, so whatever is wrong in it reads as damaged,
/// with deleting it and installing again as the next step, unless a newer pak wrote it: then the
/// next step is updating pak.
#[must_use]
pub fn failure(error: &Error) -> Failure {
    let errors = error.messages();
    let is_damaged = errors.iter().any(|message| message.id() == Id::Damaged);
    let resolve = if is_damaged {
        Message::new(Id::DeleteAndInstall).with("file", FILE_NAME)
    } else {
        Message::new(Id::UpdatePak)
    };
    Failure {
        errors,
        resolve: Some(resolve),
    }
}

/// What `pak.lock` records.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lock {
    packages: BTreeMap<PackageVersion, Locked>,
    aliases: BTreeMap<NonEmpty, PackageVersion>,
}

impl Lock {
    /// Each resolved package once, by name and version.
    #[must_use]
    pub fn packages(&self) -> &BTreeMap<PackageVersion, Locked> {
        &self.packages
    }

    /// Each alias in `.pak.json`, to the package it resolved to.
    #[must_use]
    pub fn aliases(&self) -> &BTreeMap<NonEmpty, PackageVersion> {
        &self.aliases
    }

    /// Records `package`, in place of any earlier record of the same version.
    pub fn insert(&mut self, package: PackageVersion, locked: Locked) {
        self.packages.insert(package, locked);
    }

    /// Records that `alias` resolved to `package`.
    ///
    /// # Errors
    ///
    /// Returns [`ProblemKind::UnknownPackage`] when `package` isn't recorded.
    pub fn alias(&mut self, alias: NonEmpty, package: PackageVersion) -> Result<(), ProblemKind> {
        if !self.packages.contains_key(&package) {
            return Err(ProblemKind::UnknownPackage);
        }
        self.aliases.insert(alias, package);
        Ok(())
    }

    /// The package a dependency key resolved to, under its alias or its full package name.
    #[must_use]
    pub fn dependency(&self, key: &str) -> Option<&PackageVersion> {
        NonEmpty::new(key)
            .and_then(|alias| self.aliases.get(&alias))
            .or_else(|| self.packages.keys().find(|id| id.name.to_string() == key))
    }

    /// How the dependency `key` on a `.pak` file or a folder, which now holds `package` and
    /// would be recorded as `record`, stands against what the lockfile records for `key`: under
    /// its alias, or under its name when the key is the package's name and so no alias.
    #[must_use]
    pub fn standing(&self, key: &str, package: &PackageVersion, record: &Locked) -> Standing {
        let Some((locked, recorded)) = self
            .dependency(key)
            .and_then(|locked| Some((locked, self.packages.get(locked)?)))
        else {
            return Standing::New;
        };
        // A path record's git and rev locate the source. Only a GitHub revision pins its contents.
        let same_revision = match (recorded, record) {
            (Locked::Github { rev: old, .. }, Locked::Github { rev: new, .. }) => old == new,
            _ => true,
        };
        if recorded.source() != record.source() {
            Standing::New
        } else if locked == package && same_revision && recorded.cksum() == record.cksum() {
            Standing::Same
        } else {
            Standing::Changed {
                locked: locked.clone(),
            }
        }
    }

    /// The lockfile's text: the same for the same contents, packages and aliases in order, one
    /// package per line, so a change to one package changes one line.
    #[must_use]
    pub fn to_text(&self) -> String {
        let packages = self
            .packages
            .iter()
            .map(|(id, locked)| (id.to_string(), locked.to_line()));
        let aliases = self
            .aliases
            .iter()
            .map(|(alias, id)| (alias.to_string(), json_string(&id.to_string())));
        format!(
            "{{\n  \"lockVersion\": {VERSION},\n  \"packages\": {},\n  \"aliases\": {}\n}}\n",
            object(packages),
            object(aliases)
        )
    }
}

/// How a dependency on a `.pak` file stands against the lockfile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// The lockfile records no package from that file for the dependency.
    New,
    /// The file holds the package and files the lockfile records.
    Same,
    /// The file was rebuilt since the lockfile recorded `locked` from it.
    Changed {
        /// What the lockfile records.
        locked: PackageVersion,
    },
}

/// A JSON object nested one level, one entry per line; `{}` when empty.
fn object(entries: impl Iterator<Item = (String, String)>) -> String {
    let lines: Vec<String> = entries
        .map(|(key, value)| format!("    {}: {value}", json_string(&key)))
        .collect();
    if lines.is_empty() {
        "{}".to_owned()
    } else {
        format!("{{\n{}\n  }}", lines.join(",\n"))
    }
}

/// `text` as a JSON string, quoted and escaped.
fn json_string(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// One version of one package, `@owner/name@version`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageVersion {
    /// The package.
    pub name: PackageName,
    /// Its version.
    pub version: Version,
}

impl PackageVersion {
    /// Reads `@owner/name@version`.
    ///
    /// # Errors
    ///
    /// Returns the first rule `text` breaks.
    pub fn parse(text: &str) -> Result<Self, ProblemKind> {
        let Some((name, version)) = split_at_version(text) else {
            PackageName::parse(text).map_err(ProblemKind::Name)?;
            return Err(ProblemKind::NoVersion);
        };
        Ok(Self {
            name: PackageName::parse(name).map_err(ProblemKind::Name)?,
            version: Version::parse(version)?,
        })
    }
}

impl fmt::Display for PackageVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.name, self.version)
    }
}

/// An installed release version or the commit of a revision pin.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Version {
    /// A version selected from releases or a local package.
    Release(semver::Version),
    /// The commit selected by a revision pin.
    Commit(String),
}

impl Version {
    /// Reads a release version or a hexadecimal commit ID.
    ///
    /// # Errors
    ///
    /// Returns the version error when neither form is valid.
    pub fn parse(text: &str) -> Result<Self, ProblemKind> {
        match semver::Version::parse(text) {
            Ok(version) => Ok(Self::Release(version)),
            Err(_) if Self::is_commit(text) => Ok(Self::Commit(text.to_owned())),
            Err(error) => Err(ProblemKind::Version(error.to_string())),
        }
    }

    /// Whether text is a commit ID or an unambiguous prefix long enough to resolve.
    #[must_use]
    pub fn is_commit(text: &str) -> bool {
        (4..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    }

    /// Its release version, when this is a release rather than a revision pin.
    #[must_use]
    pub fn release(&self) -> Option<&semver::Version> {
        match self {
            Self::Release(version) => Some(version),
            Self::Commit(_) => None,
        }
    }
}

impl From<semver::Version> for Version {
    fn from(version: semver::Version) -> Self {
        Self::Release(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Release(version) => version.fmt(f),
            Self::Commit(commit) => f.write_str(commit),
        }
    }
}

/// Text that says something: a git address, a commit, an alias.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonEmpty(String);

impl NonEmpty {
    /// `text`, or `None` when it is empty.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| Self(text.to_owned()))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NonEmpty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A locked package's record: where it came from, with the fields that source records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locked {
    /// From the registry.
    Registry {
        /// The checksum of its files.
        cksum: Cksum,
        /// The installed files' checksum when it differs from `cksum`.
        installed: Option<Cksum>,
    },
    /// From a GitHub repository.
    Github {
        /// The repository.
        repo: GithubRepo,
        /// The checksum of its files.
        cksum: Cksum,
        /// The installed files' checksum when it differs from `cksum`.
        installed: Option<Cksum>,
        /// The commit it resolved to.
        rev: NonEmpty,
    },
    /// From a `.pak` file on this machine.
    File {
        /// Where the file is.
        path: DependencyPath,
        /// The checksum of its files.
        cksum: Cksum,
        /// The installed files' checksum when it differs from `cksum`.
        installed: Option<Cksum>,
    },
    /// From a project on disk.
    Path {
        /// Where the project is.
        path: DependencyPath,
        /// The checksum of the files copied from it.
        cksum: Option<Cksum>,
        /// The installed files' checksum when it differs from `cksum`.
        installed: Option<Cksum>,
        /// Where it is cloned from when its folder is missing.
        git: Option<NonEmpty>,
        /// The commit it was cloned at.
        rev: Option<NonEmpty>,
    },
}

impl Locked {
    /// The record as one line of JSON, its fields in [`LOCKED_FIELDS`] order.
    fn to_line(&self) -> String {
        let (git, rev) = match self {
            Self::Registry { .. } | Self::File { .. } => (None, None),
            Self::Github { rev, .. } => (None, Some(rev)),
            Self::Path { git, rev, .. } => (git.as_ref(), rev.as_ref()),
        };
        let cksum = self.cksum();
        let values = [
            Some(self.source()),
            cksum.map(ToString::to_string),
            self.installed()
                .filter(|installed| Some(*installed) != cksum)
                .map(ToString::to_string),
            git.map(ToString::to_string),
            rev.map(ToString::to_string),
        ];
        let fields: Vec<String> = LOCKED_FIELDS
            .iter()
            .zip(values)
            .filter_map(|(field, value)| Some(format!("\"{field}\": {}", json_string(&value?))))
            .collect();
        format!("{{ {} }}", fields.join(", "))
    }

    /// The checksum of its files; `None` for a path package that records none.
    #[must_use]
    pub fn cksum(&self) -> Option<&Cksum> {
        match self {
            Self::Registry { cksum, .. }
            | Self::Github { cksum, .. }
            | Self::File { cksum, .. } => Some(cksum),
            Self::Path { cksum, .. } => cksum.as_ref(),
        }
    }

    /// The separate installed files' checksum, when the record has one.
    #[must_use]
    pub fn installed(&self) -> Option<&Cksum> {
        match self {
            Self::Registry { installed, .. }
            | Self::Github { installed, .. }
            | Self::File { installed, .. }
            | Self::Path { installed, .. } => installed.as_ref(),
        }
    }

    /// Its `source`, as [`LockSource::parse`] reads it.
    pub(crate) fn source(&self) -> String {
        match self {
            Self::Registry { .. } => REGISTRY_SOURCE.to_owned(),
            Self::Github { repo, .. } => format!("{GITHUB_SOURCE}{repo}"),
            Self::File { path, .. } => format!("{FILE_SOURCE}{path}"),
            Self::Path { path, .. } => format!("{PATH_SOURCE}{path}"),
        }
    }
}

/// A locked package's `source`, as `pak.lock` spells it.
enum LockSource {
    /// `registry`.
    Registry,
    /// `github:owner/repo`; the lockfile records the commit in `rev`, never a pin here.
    Github(GithubRepo),
    /// `file:<path>`.
    File(DependencyPath),
    /// `path:<path>`.
    Path(DependencyPath),
}

impl LockSource {
    fn parse(text: &str) -> Result<Self, ProblemKind> {
        if text == REGISTRY_SOURCE {
            return Ok(Self::Registry);
        }
        if let Some(rest) = text.strip_prefix(GITHUB_SOURCE) {
            return GithubRepo::parse(rest)
                .map(Self::Github)
                .ok_or(ProblemKind::Source);
        }
        let path = |rest| DependencyPath::parse(rest).map_err(ProblemKind::Path);
        if let Some(rest) = text.strip_prefix(FILE_SOURCE) {
            return Ok(Self::File(path(rest)?));
        }
        if let Some(rest) = text.strip_prefix(PATH_SOURCE) {
            return Ok(Self::Path(path(rest)?));
        }
        Err(ProblemKind::Source)
    }
}

impl Fields<ProblemKind> {
    fn lock(&mut self, root: &Map<String, Value>) -> Lock {
        let mut ids = BTreeSet::new();
        let packages = if let Some(value) = root.get("packages") {
            self.packages(value, &mut ids)
        } else {
            self.fail("packages", Shape::Missing);
            BTreeMap::new()
        };
        let aliases = root
            .get("aliases")
            .map(|value| self.aliases(value, &ids))
            .unwrap_or_default();
        self.unknown_fields("", root, &["lockVersion", "packages", "aliases"]);
        Lock { packages, aliases }
    }

    fn unknown_fields(&mut self, parent: &str, map: &Map<String, Value>, known: &[&str]) {
        for key in map.keys().filter(|key| !known.contains(&key.as_str())) {
            if parent.is_empty() {
                self.unknown(key);
            } else {
                self.unknown(&join(parent, key));
            }
        }
    }

    /// The packages; `ids` gets every well-formed key, so an alias to a package whose record
    /// is broken isn't reported twice.
    fn packages(
        &mut self,
        value: &Value,
        ids: &mut BTreeSet<PackageVersion>,
    ) -> BTreeMap<PackageVersion, Locked> {
        let mut packages = BTreeMap::new();
        let Some(map) = self.object("packages", value) else {
            return packages;
        };
        for (key, record) in map {
            let field = join("packages", key);
            let id = self.check(&field, PackageVersion::parse(key));
            let locked = self.locked(&field, record);
            if let Some(id) = id {
                ids.insert(id.clone());
                if let Some(locked) = locked {
                    packages.insert(id, locked);
                }
            }
        }
        packages
    }

    fn locked(&mut self, field: &str, value: &Value) -> Option<Locked> {
        let map = self.object(field, value)?;
        let [
            source_field,
            cksum_field,
            installed_field,
            git_field,
            rev_field,
        ] = LOCKED_FIELDS.map(|name| join(field, name));
        let source = if let Some(value) = map.get("source") {
            self.text(&source_field, value)
                .and_then(|text| self.check(&source_field, LockSource::parse(&text)))
        } else {
            self.fail(&source_field, Shape::Missing);
            None
        };
        let mut checksum = |key, field| {
            let text = self.text(field, map.get(key)?)?;
            self.check(field, Cksum::parse(&text).ok_or(ProblemKind::Cksum))
        };
        let cksum = checksum("cksum", cksum_field.as_str());
        let installed = checksum("installed", installed_field.as_str())
            .filter(|installed| Some(installed) != cksum.as_ref());
        let git = map
            .get("git")
            .and_then(|value| self.text(&git_field, value))
            .map(NonEmpty);
        let rev = map
            .get("rev")
            .and_then(|value| self.text(&rev_field, value))
            .map(NonEmpty);
        self.unknown_fields(field, map, &LOCKED_FIELDS);
        let source = source?;
        let is_path = matches!(source, LockSource::Path(_));
        let is_github = matches!(source, LockSource::Github(_));
        if !is_path && !map.contains_key("cksum") {
            self.fail(&cksum_field, Shape::Missing);
        }
        if !is_path && map.contains_key("git") {
            self.fail(&git_field, ProblemKind::GitNeedsPath);
        }
        if !is_path && !is_github && map.contains_key("rev") {
            self.fail(&rev_field, ProblemKind::RevNeedsGit);
        }
        if is_github && !map.contains_key("rev") {
            self.fail(&rev_field, Shape::Missing);
        }
        Some(match source {
            LockSource::Registry => Locked::Registry {
                cksum: cksum?,
                installed,
            },
            LockSource::Github(repo) => Locked::Github {
                repo,
                cksum: cksum?,
                installed,
                rev: rev?,
            },
            LockSource::File(path) => Locked::File {
                path,
                cksum: cksum?,
                installed,
            },
            LockSource::Path(path) => Locked::Path {
                path,
                cksum,
                installed,
                git,
                rev,
            },
        })
    }

    fn aliases(
        &mut self,
        value: &Value,
        ids: &BTreeSet<PackageVersion>,
    ) -> BTreeMap<NonEmpty, PackageVersion> {
        let mut aliases = BTreeMap::new();
        let Some(map) = self.object("aliases", value) else {
            return aliases;
        };
        for (alias, target) in map {
            let field = join("aliases", alias);
            let alias = NonEmpty::new(alias);
            if alias.is_none() {
                self.fail(&field, Shape::Empty);
            }
            let Some(text) = self.text(&field, target) else {
                continue;
            };
            let Some(id) = self.check(&field, PackageVersion::parse(&text)) else {
                continue;
            };
            if !ids.contains(&id) {
                self.fail(&field, ProblemKind::UnknownPackage);
            } else if let Some(alias) = alias {
                aliases.insert(alias, id);
            }
        }
        aliases
    }
}

/// What is wrong with a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// What any JSON field can get wrong: its syntax, presence, type or emptiness.
    Shape(Shape),
    /// `lockVersion` names a version this client doesn't know.
    UnsupportedVersion,
    /// A field the lockfile doesn't define.
    UnknownField,
    /// A package name breaks a naming rule.
    Name(NameError),
    /// A locked package key has no version.
    NoVersion,
    /// Not a Semantic Versioning 2.0 version.
    // The message, not the `semver::Error`: problems are `Clone + Eq`, and that error is neither.
    Version(String),
    /// A source pak doesn't know.
    Source,
    /// A path breaks a path rule.
    Path(PathError),
    /// Not `sha256:` and 64 lowercase hex digits.
    Cksum,
    /// `git` on a package that isn't a path package.
    GitNeedsPath,
    /// `rev` on a package that isn't a GitHub or path package.
    RevNeedsGit,
    /// An alias names a package not in `packages`.
    UnknownPackage,
}

impl From<Shape> for ProblemKind {
    fn from(shape: Shape) -> Self {
        Self::Shape(shape)
    }
}

/// pak writes `pak.lock` and a person never edits it, so every problem reads the same: the file
/// is damaged, and the fix is to delete it and install again. Only a newer `lockVersion` differs.
impl Explain for ProblemKind {
    fn explain(&self, _: &[String]) -> Message {
        let id = match self {
            Self::UnsupportedVersion => Id::NeedsNewerPak,
            _ => Id::Damaged,
        };
        Message::new(id).with("file", FILE_NAME)
    }
}
