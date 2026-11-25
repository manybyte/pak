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

//! Diagnostics for the packages and paths one installed build reaches.

use std::collections::{BTreeMap, BTreeSet};

use super::path::link_order;
use super::{Installed, folder};
use crate::include;
use crate::init::INSTALL_FOLDER;
use crate::lock::{Lock, PackageVersion};
use crate::manifest::{GitPin, Manifest, PackageName, Source};
use crate::message::{Id, Join, Message, ToMessage, Value};
use crate::resolve::Warning;
use crate::shown::Shown;

/// The short include view for the packages one build links.
#[must_use]
pub fn include_view(packages: &[Installed<'_>]) -> include::IncludeView {
    // A cycle is a path error, but does not keep install or check from reporting conflicts.
    let ordered = link_order(packages);
    include::view(ordered.as_deref().unwrap_or(packages))
}

/// Ambiguous short paths and how to reach each file.
#[must_use]
pub fn include_warnings(packages: &[Installed<'_>]) -> Vec<Message> {
    include_view(packages).warnings
}

/// Errors for two versions reached by package links and later header roots. Paths are relative to
/// `.paks`, after following links; folders installed but not reached do not count.
#[must_use]
pub fn linked_twice(paths: &[String], lock: Option<&Lock>) -> Vec<Message> {
    let mut reached: BTreeMap<PackageName, BTreeSet<PackageVersion>> = BTreeMap::new();
    for path in paths {
        let mut parts = path.split('/');
        let (Some(owner), Some(versioned)) = (parts.next(), parts.next()) else {
            continue;
        };
        if let Ok(id) = PackageVersion::parse(&format!("{owner}/{versioned}")) {
            reached.entry(id.name.clone()).or_default().insert(id);
        }
    }
    reached
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(name, ids)| {
            ids.into_iter().fold(
                Message::new(Id::LinkedTwice).with("package", name.to_string()),
                |message, id| {
                    let aliases: Vec<_> = lock
                        .into_iter()
                        .flat_map(Lock::aliases)
                        .filter(|(_, package)| **package == id)
                        .map(|(alias, _)| Shown(alias.as_str()))
                        .collect();
                    let key = if aliases.is_empty() {
                        Value::from(id.name.to_string())
                    } else {
                        Value::list(aliases, Join::Comma)
                    };
                    message.detail(
                        Message::new(Id::LinkedFolder)
                            .with(
                                "folder",
                                format!("{INSTALL_FOLDER}/{}", folder(&id.name, &id.version)),
                            )
                            .with("key", key),
                    )
                },
            )
        })
        .collect()
}

/// Include conflicts, unmatched alternatives and accepted version conflicts in the installed build.
#[must_use]
pub fn warnings(packages: &[Installed<'_>], project: &Manifest) -> Vec<Message> {
    let mut warnings = include_warnings(packages);
    for package in packages {
        warnings.extend(package.build.warnings.iter().cloned());
        for dependency in package
            .manifest
            .dependencies
            .iter()
            .chain(&package.manifest.peer_dependencies)
        {
            let (name, requirement) = match &dependency.source {
                Source::Registry { name, requirement } => (Some(name), Some(requirement)),
                Source::Path { name, version, .. } => (Some(name), version.as_ref()),
                Source::Github {
                    repo,
                    pin: Some(GitPin::Requirement(requirement)),
                } => {
                    let name = packages
                        .iter()
                        .find(|other| {
                            other.name.owner() == repo.owner() && other.name.name() == repo.name()
                        })
                        .map(|other| other.name);
                    (name, Some(requirement))
                }
                _ => (None, None),
            };
            if let (Some(name), Some(requirement)) = (name, requirement)
                && project.allow_conflicts.contains(name)
                && let Some(using) = packages.iter().find(|other| other.name == name)
                && let Some(version) = using.version.release()
                && !requirement.matches(version)
            {
                warnings.push(
                    Warning::BuiltFor {
                        by: package.name.clone(),
                        name: name.clone(),
                        requirement: requirement.clone(),
                        version: version.clone(),
                    }
                    .to_message(),
                );
            }
        }
    }
    warnings
}
