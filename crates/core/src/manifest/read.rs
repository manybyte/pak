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

//! Walks a manifest's JSON field by field, checking each against the spec and noting every
//! problem and warning with its field path.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::{
    Alternative, Compatibility, Dependency, DependencyPath, Entry, Error, FILE_SOURCE, File,
    FilePath, GITHUB_SOURCE, GitPin, GithubRepo, License, Main, Manifest, PackageName, Parsed,
    PathError, ProblemKind, Scripts, Source, Warning, WarningKind, split_at_version,
};
use crate::fields::{self, Fields, Shape, join};

/// The most characters a description may have.
pub(super) const MAX_DESCRIPTION: usize = 200;

pub(super) fn read(text: &str) -> Result<Parsed, Error> {
    let root = fields::root(text, "pak", 1, ProblemKind::UnsupportedFormat)?;
    let mut fields = Fields::default();
    let manifest = fields.manifest(&root);
    Error::unless_empty(fields.problems)?;
    Ok(Parsed {
        manifest,
        warnings: fields
            .unknown
            .iter()
            .map(|field| Warning::new(field, WarningKind::UnknownField))
            .collect(),
    })
}

impl Fields<ProblemKind> {
    fn texts(&mut self, field: &str, value: &Value) -> Vec<String> {
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        items
            .iter()
            .enumerate()
            .filter_map(|(position, item)| self.text(&join(field, position), item))
            .collect()
    }

    fn file_path(&mut self, field: &str, value: &Value) -> Option<FilePath> {
        let text = self.string(field, value)?;
        self.check(
            field,
            FilePath::parse(text).map_err(|error| bad_path(error, text)),
        )
    }

    fn manifest(&mut self, root: &Map<String, Value>) -> Manifest {
        let mut manifest = Manifest {
            pak: 1,
            ..Manifest::default()
        };
        for (key, value) in root {
            let field = key.as_str();
            match field {
                "pak" => {}
                "name" => manifest.name = self.name(field, value),
                "version" => manifest.version = self.version(field, value),
                "description" => manifest.description = self.description(field, value),
                "license" => manifest.license = self.license(field, value),
                "tags" => manifest.tags = self.tags(field, value),
                "main" => manifest.main = self.main(field, value),
                "files" => manifest.files = Some(self.entries(field, value)),
                "profiles" => manifest.profiles = self.profiles(field, value),
                "kinds" => manifest.kinds = self.kinds(field, value),
                "exclude" => manifest.exclude = self.texts(field, value),
                "compatibility" => manifest.compatibility = self.compatibility(field, value),
                "dependencies" => manifest.dependencies = self.dependencies(field, value),
                "peerDependencies" => manifest.peer_dependencies = self.dependencies(field, value),
                "use" => manifest.uses = self.uses(field, value, root.get("dependencies")),
                "glossary" => manifest.glossary = self.glossary(field, value),
                "allowConflicts" => manifest.allow_conflicts = self.package_names(field, value),
                "overrides" => manifest.overrides = self.overrides(field, value),
                "scripts" => manifest.scripts = self.scripts(field, value),
                "authors" => manifest.authors = Some(value.clone()),
                "repository" => manifest.repository = Some(value.clone()),
                "homepage" => manifest.homepage = self.text(field, value),
                "readme" => manifest.readme = self.text(field, value),
                _ => self.unknown(field),
            }
        }
        manifest
    }

    fn name(&mut self, field: &str, value: &Value) -> Option<PackageName> {
        let text = self.string(field, value)?;
        self.check(field, parse_name(text))
    }

    fn version(&mut self, field: &str, value: &Value) -> Option<semver::Version> {
        let text = self.string(field, value)?;
        self.check(field, parse_version(text))
    }

    fn description(&mut self, field: &str, value: &Value) -> Option<String> {
        let text = self.string(field, value)?;
        if text.contains(['\n', '\r']) {
            self.fail(field, ProblemKind::NotOneLine);
            return None;
        }
        if text.chars().count() > MAX_DESCRIPTION {
            self.fail(field, ProblemKind::TooLong);
            return None;
        }
        Some(text.to_owned())
    }

    fn license(&mut self, field: &str, value: &Value) -> Option<License> {
        let text = self.string(field, value)?;
        self.check(field, License::parse(text).map_err(ProblemKind::License))
    }

    fn tags(&mut self, field: &str, value: &Value) -> Vec<String> {
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        let mut tags = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let field = join(field, position);
            let Some(tag) = self.text(&field, item) else {
                continue;
            };
            if tag.chars().any(char::is_uppercase) {
                self.fail(&field, ProblemKind::NotLowercase);
            } else {
                tags.push(tag);
            }
        }
        tags
    }

    fn main(&mut self, field: &str, value: &Value) -> Option<Main> {
        match value {
            Value::String(_) => self.file_path(field, value).map(Main::Path),
            Value::Object(map) => {
                let mut paths = BTreeMap::new();
                for (key, value) in map {
                    if let Some(path) = self.file_path(&join(field, key), value) {
                        paths.insert(key.clone(), path);
                    }
                }
                Some(Main::Map(paths))
            }
            _ => {
                self.fail(
                    field,
                    Shape::WrongType {
                        expected: "a string or an object",
                    },
                );
                None
            }
        }
    }

    fn entries(&mut self, field: &str, value: &Value) -> Vec<Entry> {
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        items
            .iter()
            .enumerate()
            .filter_map(|(position, item)| self.entry(&join(field, position), item))
            .collect()
    }

    fn entry(&mut self, field: &str, value: &Value) -> Option<Entry> {
        let Value::Array(items) = value else {
            return self
                .file(field, value, false)
                .map(|(file, _)| Entry::File(file));
        };
        if items.is_empty() {
            self.fail(field, Shape::Empty);
            return None;
        }
        let mut alternatives = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let field = join(field, position);
            if item.is_array() {
                self.fail(&field, ProblemKind::NestedList);
            } else if let Some((file, target)) = self.file(&field, item, true) {
                alternatives.push(Alternative { file, target });
            }
        }
        Some(Entry::Alternatives(alternatives))
    }

    /// Reads a path string or `{ path, kind?, to? }`, plus `for` inside a sub-list.
    fn file(
        &mut self,
        field: &str,
        value: &Value,
        is_alternative: bool,
    ) -> Option<(File, Option<Compatibility>)> {
        let map = match value {
            Value::String(_) => {
                let path = self.file_path(field, value)?;
                return Some((
                    File {
                        path,
                        kind: None,
                        to: None,
                    },
                    None,
                ));
            }
            Value::Object(map) => map,
            _ => {
                self.fail(
                    field,
                    Shape::WrongType {
                        expected: "a path or an object",
                    },
                );
                return None;
            }
        };
        let problems = self.problems.len();
        let (mut path, mut kind, mut to, mut target) = (None, None, None, None);
        for (key, value) in map {
            let field = join(field, key);
            match key.as_str() {
                "path" => path = self.file_path(&field, value),
                "kind" => kind = self.text(&field, value),
                "to" => to = self.file_path(&field, value),
                "for" if is_alternative => {
                    target = self
                        .text(&field, value)
                        .and_then(|text| self.check(&field, parse_compatibility(&text)));
                }
                _ => self.unknown(&field),
            }
        }
        if !map.contains_key("path") {
            self.fail(&join(field, "path"), Shape::Missing);
        }
        if self.problems.len() > problems {
            return None;
        }
        Some((
            File {
                path: path?,
                kind,
                to,
            },
            target,
        ))
    }

    fn profiles(&mut self, field: &str, value: &Value) -> Vec<(String, Vec<Entry>)> {
        let Some(map) = self.object(field, value) else {
            return Vec::new();
        };
        let mut profiles = Vec::new();
        for (name, value) in map {
            let field = join(field, name);
            if name.is_empty() {
                self.fail(&field, Shape::Empty);
            }
            profiles.push((name.clone(), self.entries(&field, value)));
        }
        profiles
    }

    fn kinds(&mut self, field: &str, value: &Value) -> BTreeMap<String, Vec<String>> {
        let Some(map) = self.object(field, value) else {
            return BTreeMap::new();
        };
        let mut owners: BTreeMap<String, String> = BTreeMap::new();
        let mut kinds = BTreeMap::new();
        for (kind, value) in map {
            let field = join(field, kind);
            if kind.is_empty() {
                self.fail(&field, Shape::Empty);
            }
            let Some(items) = self.array(&field, value) else {
                continue;
            };
            let mut endings = Vec::new();
            for (position, item) in items.iter().enumerate() {
                let field = join(&field, position);
                let Some(ending) = self.text(&field, item) else {
                    continue;
                };
                match owners.get(&ending) {
                    Some(first) if first != kind => {
                        let first = first.clone();
                        self.fail(&field, ProblemKind::EndingUnderTwoKinds { ending, first });
                    }
                    Some(_) => {}
                    None => {
                        owners.insert(ending.clone(), kind.clone());
                        endings.push(ending);
                    }
                }
            }
            kinds.insert(kind.clone(), endings);
        }
        kinds
    }

    fn compatibility(&mut self, field: &str, value: &Value) -> Vec<Vec<Compatibility>> {
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        let mut groups = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let field = join(field, position);
            match item {
                Value::Array(choices) if choices.is_empty() => {
                    self.fail(&field, Shape::Empty);
                }
                Value::Array(choices) => {
                    let mut group = Vec::new();
                    for (position, choice) in choices.iter().enumerate() {
                        let field = join(&field, position);
                        if choice.is_array() {
                            self.fail(&field, ProblemKind::NestedList);
                        } else if let Some(entry) = self.compatibility_entry(&field, choice) {
                            group.push(entry);
                        }
                    }
                    groups.push(group);
                }
                _ => groups.extend(
                    self.compatibility_entry(&field, item)
                        .map(|entry| vec![entry]),
                ),
            }
        }
        groups
    }

    fn compatibility_entry(&mut self, field: &str, value: &Value) -> Option<Compatibility> {
        let text = self.string(field, value)?;
        self.check(field, parse_compatibility(text))
    }

    fn dependencies(&mut self, field: &str, value: &Value) -> Vec<Dependency> {
        let Some(map) = self.object(field, value) else {
            return Vec::new();
        };
        map.iter()
            .filter_map(|(key, value)| self.dependency(&join(field, key), key, value))
            .collect()
    }

    fn overrides(&mut self, field: &str, value: &Value) -> Vec<Dependency> {
        let Some(entries) = self.object(field, value) else {
            return Vec::new();
        };
        let mut overrides = Vec::new();
        for (key, value) in entries {
            let field = join(field, key);
            let Some(name) = self.check(&field, parse_name(key)) else {
                continue;
            };
            if value.get("profile").is_some() {
                self.fail(&join(&field, "profile"), ProblemKind::OverrideProfile);
            }
            if let Some(dependency) = self.dependency(&field, key, value) {
                if let Source::Registry { name: source, .. } = &dependency.source
                    && *source != name
                {
                    self.fail(&join(&field, "pak"), ProblemKind::OverrideName(name));
                }
                overrides.push(dependency);
            }
        }
        overrides
    }

    fn dependency(&mut self, field: &str, key: &str, value: &Value) -> Option<Dependency> {
        match value {
            Value::String(text) => {
                let name = self.check(field, parse_name(key));
                let requirement = self.check(field, parse_requirement(text));
                Some(Dependency {
                    key: key.to_owned(),
                    source: Source::Registry {
                        name: name?,
                        requirement: requirement?,
                    },
                    profile: None,
                })
            }
            Value::Object(map) => self.dependency_object(field, key, map),
            _ => {
                self.fail(
                    field,
                    Shape::WrongType {
                        expected: "a requirement or an object",
                    },
                );
                None
            }
        }
    }

    fn dependency_object(
        &mut self,
        field: &str,
        key: &str,
        map: &Map<String, Value>,
    ) -> Option<Dependency> {
        let problems = self.problems.len();
        let (mut pak, mut profile, mut path, mut version) = (None, None, None, None);
        let (mut git, mut rev) = (None, None);
        for (name, value) in map {
            let field = join(field, name);
            match name.as_str() {
                "pak" => {
                    pak = self
                        .string(&field, value)
                        .and_then(|text| self.check(&field, parse_source(text)));
                }
                "profile" => profile = self.text(&field, value),
                "path" => {
                    path = self.string(&field, value).and_then(|text| {
                        self.check(
                            &field,
                            DependencyPath::parse(text).map_err(|error| bad_path(error, text)),
                        )
                    });
                }
                "version" => {
                    version = self
                        .string(&field, value)
                        .and_then(|text| self.check(&field, parse_requirement(text)));
                }
                "git" => git = self.text(&field, value),
                "rev" => rev = self.text(&field, value),
                _ => self.unknown(&field),
            }
        }
        let (has_pak, has_path) = (map.contains_key("pak"), map.contains_key("path"));
        match (has_pak, has_path) {
            (true, true) => self.fail(field, ProblemKind::TwoSources),
            (false, false) => self.fail(field, ProblemKind::NeedsSource),
            _ => {}
        }
        if !has_path {
            for name in ["version", "git", "rev"] {
                if map.contains_key(name) {
                    self.fail(&join(field, name), ProblemKind::NeedsPath);
                }
            }
        }
        if has_pak && key.is_empty() {
            self.fail(field, Shape::Empty);
        }
        let name = if has_path && !has_pak {
            self.check(field, parse_name(key))
        } else {
            None
        };
        if self.problems.len() > problems {
            return None;
        }
        let source = match (pak, name) {
            (Some(source), _) => source,
            (None, Some(name)) => Source::Path {
                name,
                path: path?,
                version,
                git,
                rev,
            },
            (None, None) => return None,
        };
        Some(Dependency {
            key: key.to_owned(),
            source,
            profile,
        })
    }

    fn uses(&mut self, field: &str, value: &Value, dependencies: Option<&Value>) -> Vec<String> {
        let keys = dependencies.and_then(Value::as_object);
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        let mut uses = Vec::new();
        for (position, item) in items.iter().enumerate() {
            let field = join(field, position);
            let Some(key) = self.text(&field, item) else {
                continue;
            };
            if keys.is_some_and(|keys| keys.contains_key(&key)) {
                uses.push(key);
            } else {
                self.fail(&field, ProblemKind::UnknownDependency);
            }
        }
        uses
    }

    fn glossary(&mut self, field: &str, value: &Value) -> BTreeMap<String, Vec<String>> {
        let Some(map) = self.object(field, value) else {
            return BTreeMap::new();
        };
        let mut glossary = BTreeMap::new();
        for (term, value) in map {
            let field = join(field, term);
            if term.is_empty() {
                self.fail(&field, Shape::Empty);
            }
            glossary.insert(term.clone(), self.texts(&field, value));
        }
        glossary
    }

    fn package_names(&mut self, field: &str, value: &Value) -> Vec<PackageName> {
        let Some(items) = self.array(field, value) else {
            return Vec::new();
        };
        items
            .iter()
            .enumerate()
            .filter_map(|(position, item)| self.name(&join(field, position), item))
            .collect()
    }

    fn scripts(&mut self, field: &str, value: &Value) -> Scripts {
        let mut scripts = Scripts::default();
        let Some(map) = self.object(field, value) else {
            return scripts;
        };
        for (name, value) in map {
            let field = join(field, name);
            if name == "prepack" {
                scripts.prepack = self.text(&field, value);
            } else {
                self.unknown(&field);
            }
        }
        scripts
    }
}

fn parse_name(text: &str) -> Result<PackageName, ProblemKind> {
    PackageName::parse(text).map_err(|error| ProblemKind::Name(error, text.to_owned()))
}

fn bad_path(error: PathError, text: &str) -> ProblemKind {
    ProblemKind::Path(error, text.to_owned())
}

fn parse_version(text: &str) -> Result<semver::Version, ProblemKind> {
    semver::Version::parse(text).map_err(|error| ProblemKind::Version(error.to_string()))
}

fn parse_requirement(text: &str) -> Result<semver::VersionReq, ProblemKind> {
    semver::VersionReq::parse(text).map_err(|error| ProblemKind::Requirement(error.to_string()))
}

/// Reads `name` or `name@version`, where the version is numbers separated by dots.
fn parse_compatibility(text: &str) -> Result<Compatibility, ProblemKind> {
    let (name, version) = match text.split_once('@') {
        Some((name, version)) => (name, Some(version)),
        None => (text, None),
    };
    if name.is_empty() {
        return Err(Shape::Empty.into());
    }
    if let Some(version) = version {
        let is_numeric = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !version.split('.').all(is_numeric) {
            return Err(ProblemKind::CompatibilityVersion);
        }
    }
    Ok(Compatibility {
        name: name.to_owned(),
        version: version.map(str::to_owned),
    })
}

/// Reads a dependency's `pak`: `@owner/name@requirement` or `github:owner/repo[@req|#rev]`.
fn parse_source(text: &str) -> Result<Source, ProblemKind> {
    if let Some(rest) = text.strip_prefix(GITHUB_SOURCE) {
        return parse_github(rest);
    }
    if let Some(rest) = text.strip_prefix(FILE_SOURCE) {
        let path = DependencyPath::parse(rest).map_err(|error| bad_path(error, rest))?;
        return Ok(Source::File { path });
    }
    let Some((name, requirement)) = split_at_version(text) else {
        parse_name(text)?;
        return Err(ProblemKind::MissingRequirement);
    };
    let name = parse_name(name)?;
    let requirement = parse_requirement(requirement)?;
    Ok(Source::Registry { name, requirement })
}

fn parse_github(text: &str) -> Result<Source, ProblemKind> {
    if text.contains('@') && text.contains('#') {
        return Err(ProblemKind::RequirementAndRev);
    }
    let (repository, pin) = if let Some((repository, rev)) = text.split_once('#') {
        if rev.is_empty() {
            return Err(Shape::Empty.into());
        }
        (repository, Some(GitPin::Rev(rev.to_owned())))
    } else if let Some((repository, requirement)) = text.split_once('@') {
        let requirement = parse_requirement(requirement)?;
        (repository, Some(GitPin::Requirement(requirement)))
    } else {
        (text, None)
    };
    let repo = GithubRepo::parse(repository).ok_or(ProblemKind::GithubRepo)?;
    Ok(Source::Github { repo, pin })
}

#[cfg(test)]
mod tests;
