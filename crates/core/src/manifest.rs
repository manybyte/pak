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

//! The manifest, `.pak.json`: reads its text into typed fields and checks every rule the spec sets
//! on them. Checks that need the disk, and the extra checks publishing makes, belong elsewhere.

mod error;
mod name;
mod path;
mod read;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use crate::message::{Id, Join, Message, ToMessage, Value};
use crate::problems::Failure;

pub use error::{Error, Problem, ProblemKind, Warning, WarningKind};
pub(crate) use name::split_at_version;
pub use name::{NameError, PackageName};
pub(crate) use path::tidy;
pub use path::{DependencyPath, FilePath, PathError};

/// The manifest's file name, at the project root and at the root of every `.pak`.
pub const FILE_NAME: &str = ".pak.json";

/// How a GitHub source starts, in `.pak.json` and in `pak.lock`: `github:owner/repo`.
pub(crate) const GITHUB_SOURCE: &str = "github:";

/// A GitHub repository, `owner/repo`, as a `github:` source names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GithubRepo {
    owner: String,
    name: String,
}

impl GithubRepo {
    /// Reads `owner/repo`; `None` when either part is empty or holds `/`, or either holds `@` or
    /// `#`, which start a pin in `.pak.json` and never appear in `pak.lock`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (owner, name) = text.split_once('/')?;
        let is_part = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        };
        (is_part(owner) && is_part(name)).then(|| Self {
            owner: owner.to_owned(),
            name: name.to_owned(),
        })
    }

    /// The account or organization that owns the repository.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The repository's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for GithubRepo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// How a `.pak` file source starts, in `.pak.json` and in `pak.lock`: `file:<path>`.
pub(crate) const FILE_SOURCE: &str = "file:";

/// Reads `.pak.json` text into a manifest and the warnings found along the way.
///
/// # Errors
///
/// Returns every problem found, each naming its field, when the text is not JSON or a field
/// breaks a rule of the format.
pub fn parse(text: &str) -> Result<Parsed, Error> {
    read::read(text)
}

/// How `error` reads for the manifest `file`: each problem said to be in it, and updating pak
/// as the next step when a newer pak wrote it.
#[must_use]
pub fn failure(error: &Error, file: &str) -> Failure {
    let messages = error.messages();
    let is_newer = messages
        .iter()
        .any(|problem| problem.id() == Id::NeedsNewerPak);
    Failure {
        errors: messages
            .into_iter()
            .map(|problem| {
                Message::new(Id::InFile)
                    .with("file", file)
                    .with("problem", problem)
            })
            .collect(),
        resolve: is_newer.then(|| Message::new(Id::UpdatePak)),
    }
}

/// The project's `.pak.json` read from its `text`, `None` when the project has none: its fields,
/// and each warning to show.
///
/// # Errors
///
/// Returns that there is no `.pak.json`, with `pak init` as the next step, or every problem with
/// the text.
pub fn load(text: Option<&str>) -> Result<(Parsed, Vec<Message>), Failure> {
    let text = text.ok_or_else(not_found)?;
    let parsed = parse(text).map_err(|error| failure(&error, FILE_NAME))?;
    let shown = warnings(&parsed.warnings, FILE_NAME);
    Ok((parsed, shown))
}

/// The project has no `.pak.json`; `pak init` starts one.
#[must_use]
pub fn not_found() -> Failure {
    Failure::new(Message::new(Id::NotFound).with("path", FILE_NAME)).resolve(Message::new(Id::Init))
}

/// How each of `warnings` reads for the manifest `file`: said to be in it.
#[must_use]
pub fn warnings(warnings: &[Warning], file: &str) -> Vec<Message> {
    warnings
        .iter()
        .map(|warning| {
            Message::new(Id::InFile)
                .with("file", file)
                .with("problem", warning.to_message())
        })
        .collect()
}

/// The `.pak.json` text with the dependency `key` on the `.pak` file at `path`, with the
/// profile picked, in place of any dependency of that key or added after the others; every other
/// field kept in its order.
///
/// # Errors
///
/// Returns every problem with `text`, as [`parse`] does.
pub fn with_file_dependency(
    text: &str,
    key: &str,
    path: &DependencyPath,
    profile: Option<&str>,
) -> Result<String, Error> {
    with_dependency(text, key, ("pak", format!("{FILE_SOURCE}{path}")), profile)
}

/// The manifest text with a GitHub dependency, keeping the requirement as typed.
///
/// # Errors
///
/// Returns every manifest problem as [`parse`] does.
pub fn with_github_dependency(
    text: &str,
    key: &str,
    source: &str,
    profile: Option<&str>,
) -> Result<String, Error> {
    let written = with_dependency(text, key, ("pak", source.to_owned()), profile)?;
    parse(&written)?;
    Ok(written)
}

/// Reads a GitHub install argument through the manifest's source parser.
///
/// # Errors
///
/// Returns the source's manifest problem.
///
/// # Panics
///
/// Never: the parsed manifest contains exactly the dependency supplied.
pub fn github_argument(argument: &str) -> Result<Source, Error> {
    let source = serde_json::json!({"pak": 1, "dependencies": {"package": {"pak": argument}}});
    let parsed = parse(&source.to_string())?;
    Ok(parsed
        .manifest
        .dependencies
        .into_iter()
        .next()
        .expect("one dependency was parsed")
        .source)
}

/// Whether `argument` names a GitHub source, `github:owner/repo`, rather than a path.
#[must_use]
pub fn is_github_argument(argument: &str) -> bool {
    argument.starts_with(GITHUB_SOURCE)
}

/// The `.pak.json` text with the path dependency `key` on the package's project folder at
/// `path`, written as [`with_file_dependency`] writes one on a `.pak` file.
///
/// # Errors
///
/// Returns every problem with `text`, as [`parse`] does.
pub fn with_path_dependency(
    text: &str,
    key: &str,
    path: &DependencyPath,
    profile: Option<&str>,
) -> Result<String, Error> {
    with_dependency(text, key, ("path", path.to_string()), profile)
}

/// `text` with the dependency `key` holding the field `source` and the profile picked. A path
/// dependency of that key already there keeps its `version`, `git` and `rev`.
///
/// # Panics
///
/// Never: text [`parse`] accepts is a JSON object, and so is its `dependencies` when present.
fn with_dependency(
    text: &str,
    key: &str,
    (field, value): (&str, String),
    profile: Option<&str>,
) -> Result<String, Error> {
    parse(text)?;
    let mut root: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).expect("text parse accepts is a JSON object");
    let dependencies = root
        .entry("dependencies")
        .or_insert_with(|| serde_json::Map::new().into())
        .as_object_mut()
        .expect("parse accepts `dependencies` only as an object");
    let mut dependency = serde_json::Map::new();
    dependency.insert(field.to_owned(), value.into());
    if let Some(old) = dependencies
        .get(key)
        .and_then(serde_json::Value::as_object)
        .filter(|old| field == "path" && old.contains_key("path"))
    {
        for kept in ["version", "git", "rev"] {
            if let Some(value) = old.get(kept) {
                dependency.insert(kept.to_owned(), value.clone());
            }
        }
    }
    if let Some(profile) = profile {
        dependency.insert("profile".to_owned(), profile.into());
    }
    dependencies.insert(key.to_owned(), dependency.into());
    let mut written = serde_json::to_string_pretty(&root).expect("a JSON object always writes");
    written.push('\n');
    Ok(written)
}

/// The dependency keys `name` names: an exact key first, otherwise every dependency whose
/// package has that full name. The lockfile supplies a local archive's name even after deletion.
#[must_use]
pub fn dependency_keys<'a>(
    manifest: &'a Manifest,
    lock: &crate::lock::Lock,
    name: &str,
) -> Vec<&'a str> {
    if let Some(dependency) = manifest
        .dependencies
        .iter()
        .find(|dependency| dependency.key == name)
    {
        return vec![&dependency.key];
    }
    manifest
        .dependencies
        .iter()
        .filter(|dependency| {
            lock.dependency(&dependency.key)
                .is_some_and(|id| id.name.to_string() == name)
                || matches!(&dependency.source,
                Source::Registry { name: package, .. } | Source::Path { name: package, .. }
                    if package.to_string() == name)
        })
        .map(|dependency| dependency.key.as_str())
        .collect()
}

/// The one dependency key `package` names for `pak <command>`, as [`dependency_keys`] finds it.
///
/// # Errors
///
/// Returns that no dependency has that name, or that several do, with the command that picks one.
pub fn dependency_key<'a>(
    manifest: &'a Manifest,
    lock: &crate::lock::Lock,
    package: &str,
    command: &str,
) -> Result<&'a str, Failure> {
    let keys = dependency_keys(manifest, lock, package);
    match keys.as_slice() {
        [key] => Ok(key),
        [] => Err(Failure::new(
            Message::new(Id::NotDependency).with("package", package),
        )),
        _ => Err(Failure::new(
            Message::new(Id::AmbiguousDependency)
                .with("package", package)
                .with("keys", Value::list(keys.iter().copied(), Join::And)),
        )
        .resolve(Message::new(Id::PickDependency).with("command", command))),
    }
}

/// Removes the dependency `key` and its entry in `"use"`, preserving every other field.
///
/// # Errors
///
/// Returns every problem with `text`, as [`parse`] does.
///
/// # Panics
///
/// Never: [`parse`] accepts only a JSON object.
pub fn without_dependency(text: &str, key: &str) -> Result<String, Error> {
    parse(text)?;
    let mut root: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).expect("text parse accepts is a JSON object");
    if let Some(dependencies) = root
        .get_mut("dependencies")
        .and_then(serde_json::Value::as_object_mut)
    {
        dependencies.shift_remove(key);
    }
    if let Some(uses) = root
        .get_mut("use")
        .and_then(serde_json::Value::as_array_mut)
    {
        uses.retain(|used| used.as_str() != Some(key));
    }
    let mut written = serde_json::to_string_pretty(&root).expect("a JSON object always writes");
    written.push('\n');
    Ok(written)
}

/// Adds accepted conflict names to the manifest, preserving other fields and existing choices.
/// With no new names, returns the original text unchanged.
///
/// # Errors
///
/// Returns every problem with `text`, as [`parse`] does.
///
/// # Panics
///
/// Never: [`parse`] accepts only a JSON object and an array for `allowConflicts`.
pub fn with_allowed_conflicts(text: &str, packages: &[PackageName]) -> Result<String, Error> {
    let parsed = parse(text)?;
    let mut names = parsed.manifest.allow_conflicts;
    let mut added = false;
    for package in packages {
        if !names.contains(package) {
            names.push(package.clone());
            added = true;
        }
    }
    if !added {
        return Ok(text.to_owned());
    }
    let mut root: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(text).expect("text parse accepts is a JSON object");
    root.insert(
        "allowConflicts".to_owned(),
        names
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .into(),
    );
    let mut written = serde_json::to_string_pretty(&root).expect("a JSON object always writes");
    written.push('\n');
    Ok(written)
}

/// `name` and every name `glossary` says means the same, `name` first (spec → Glossary): a term
/// and its list, whether `name` is the term or one of the list.
#[must_use]
pub fn same_names<'a>(glossary: &'a BTreeMap<String, Vec<String>>, name: &'a str) -> Vec<&'a str> {
    let mut names = vec![name];
    for (term, others) in glossary {
        if term == name || others.iter().any(|other| other == name) {
            for same in std::iter::once(term).chain(others) {
                if !names.contains(&same.as_str()) {
                    names.push(same);
                }
            }
        }
    }
    names
}

/// A manifest that was read, with its warnings.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    /// The manifest.
    pub manifest: Manifest,
    /// Fields flagged but accepted, in the order they appear.
    pub warnings: Vec<Warning>,
}

/// The fields of a `.pak.json`, each checked against the spec.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    /// The format version, always `1`.
    pub pak: u64,
    /// `@owner/name`; required only to publish.
    pub name: Option<PackageName>,
    /// The package's version; required only to publish.
    pub version: Option<semver::Version>,
    /// One line of at most 200 characters; required only to publish.
    pub description: Option<String>,
    /// An SPDX expression; required only to publish.
    pub license: Option<License>,
    /// Lowercase tags for search and filtering.
    pub tags: Vec<String>,
    /// The entry point for tools that want one.
    pub main: Option<Main>,
    /// Files every build gets; `None` means the standard folders.
    pub files: Option<Vec<Entry>>,
    /// Named builds in manifest order, each listing the files it adds.
    pub profiles: Vec<(String, Vec<Entry>)>,
    /// File endings for each kind pak doesn't know.
    pub kinds: BTreeMap<String, Vec<String>>,
    /// Globs trimmed from `files` and `profiles`.
    pub exclude: Vec<String>,
    /// What the package works with, or what the project is. Each inner list is a choice of one.
    pub compatibility: Vec<Vec<Compatibility>>,
    /// Packages this one needs, in manifest order.
    pub dependencies: Vec<Dependency>,
    /// Shared packages the consuming project must provide, `peerDependencies`.
    pub peer_dependencies: Vec<Dependency>,
    /// The dependency keys chosen where copies of a package conflict, `use`.
    pub uses: Vec<String>,
    /// The project's terms and the other names that mean the same.
    pub glossary: BTreeMap<String, Vec<String>>,
    /// Packages whose version conflicts the project accepts, `allowConflicts`.
    pub allow_conflicts: Vec<PackageName>,
    /// Consumer-side replacements, written like dependencies.
    pub overrides: Vec<Dependency>,
    /// Commands run on the author's machine.
    pub scripts: Scripts,
    /// Display metadata, in whatever shape the author wrote.
    pub authors: Option<serde_json::Value>,
    /// Display metadata, in whatever shape the author wrote.
    pub repository: Option<serde_json::Value>,
    /// Display metadata.
    pub homepage: Option<String>,
    /// Display metadata.
    pub readme: Option<String>,
}

/// A well-formed SPDX license expression; its ids may not be on the SPDX list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct License(String);

impl License {
    fn parse(text: &str) -> Result<Self, String> {
        // Locally any well-formed expression passes; publishing checks the ids.
        let mode = spdx::ParseMode {
            allow_deprecated: true,
            allow_unknown: true,
            ..spdx::ParseMode::STRICT
        };
        spdx::Expression::parse_mode(text, mode)
            .map(|_| Self(text.to_owned()))
            .map_err(|error| error.to_string())
    }

    /// The expression as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for License {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The entry point: one path, or named paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Main {
    /// A single file or folder.
    Path(FilePath),
    /// Free-form names, each to a file or folder.
    Map(BTreeMap<String, FilePath>),
}

/// One entry in `files` or a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A file or folder.
    File(File),
    /// A sub-list: alternatives for one file, in the author's order of preference.
    Alternatives(Vec<Alternative>),
}

/// A file or folder to pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Where it is in the project.
    pub path: FilePath,
    /// Its kind, for a folder or ending pak doesn't know.
    pub kind: Option<String>,
    /// Where it goes in the package, when not its project path.
    pub to: Option<FilePath>,
}

/// One alternative in a sub-list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternative {
    /// The file.
    pub file: File,
    /// The compatibility entry it is for, written `"for"`; `None` matches any project.
    pub target: Option<Compatibility>,
}

/// A compatibility name with an optional version, as in `cc65@2.19`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compatibility {
    /// The name, matched exactly.
    pub name: String,
    /// Numbers separated by dots, as written.
    pub version: Option<String>,
}

impl fmt::Display for Compatibility {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        if let Some(version) = &self.version {
            write!(f, "@{version}")?;
        }
        Ok(())
    }
}

/// One entry in `dependencies`, `peerDependencies` or `overrides`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The property name: the package name, or the alias when `pak` is given.
    pub key: String,
    /// Where the package comes from.
    pub source: Source,
    /// The profile the project's builds use.
    pub profile: Option<String>,
}

/// Where a dependency comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A registry package and a version requirement.
    Registry {
        /// The package.
        name: PackageName,
        /// The versions accepted.
        requirement: semver::VersionReq,
    },
    /// A GitHub repository, `github:owner/repo`.
    Github {
        /// The repository.
        repo: GithubRepo,
        /// A requirement on its tags or a pinned rev; `None` follows the default branch.
        pin: Option<GitPin>,
    },
    /// A packed `.pak` file on this machine, `file:<path>`.
    File {
        /// Where the file is.
        path: DependencyPath,
    },
    /// A project on disk.
    Path {
        /// The package, from the property name.
        name: PackageName,
        /// Where the project is.
        path: DependencyPath,
        /// The version published in its place.
        version: Option<semver::VersionReq>,
        /// Where to clone it from when the path is missing.
        git: Option<String>,
        /// The revision to clone.
        rev: Option<String>,
    },
}

impl Source {
    /// A `github:` source as `.pak.json` writes it, for messages; `None` for other sources.
    #[must_use]
    pub fn github_written(&self) -> Option<String> {
        let Self::Github { repo, pin } = self else {
            return None;
        };
        Some(match pin {
            None => format!("{GITHUB_SOURCE}{repo}"),
            Some(GitPin::Requirement(requirement)) => {
                let text = requirement.to_string();
                format!(
                    "{GITHUB_SOURCE}{repo}@{}",
                    text.strip_prefix('^').unwrap_or(&text)
                )
            }
            Some(GitPin::Rev(rev)) => format!("{GITHUB_SOURCE}{repo}#{rev}"),
        })
    }
}

/// What a `github:` source pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitPin {
    /// `@requirement`: the newest tag it accepts.
    Requirement(semver::VersionReq),
    /// `#rev`: a tag, branch or commit.
    Rev(String),
}

/// The scripts a manifest defines; v1 has only `prepack`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scripts {
    /// Runs on the author's machine before packing.
    pub prepack: Option<String>,
}
