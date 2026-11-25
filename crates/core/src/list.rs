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

//! The installed dependency tree, in project order.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use crate::lock::{Lock, Locked, PackageVersion};
use crate::manifest::Manifest;
use crate::message::{Id, Message, Value};
use crate::shown::Shown;
use crate::why::{self, Error, Problem};

/// Lists locked dependencies in manifest order, expanding each installed package once.
///
/// # Errors
///
/// Returns the dependency whose locked package or installed manifest is missing.
pub fn tree(
    project: &Manifest,
    lock: &Lock,
    manifests: &BTreeMap<PackageVersion, Manifest>,
) -> Result<Vec<Message>, Error> {
    if lock.packages().is_empty() {
        return Ok(vec![Message::new(Id::UpToDate)]);
    }
    let missing = |key: &str| Error {
        package: key.to_owned(),
        kind: Problem::NotInstalled,
    };
    for dependency in &project.dependencies {
        if lock.dependency(&dependency.key).is_none() {
            return Err(missing(&dependency.key));
        }
    }
    let known = why::known(lock, manifests);
    let mut seen = BTreeSet::new();
    let mut lines = Vec::new();
    for dependency in &project.dependencies {
        let id = lock
            .dependency(&dependency.key)
            .ok_or_else(|| missing(&dependency.key))?;
        let chosen = why::chosen_for(project, lock, &known, &dependency.key)
            .ok_or_else(|| missing(&dependency.key))?;
        let mut pending = vec![(dependency, id.clone(), 0)];
        while let Some((dependency, id, depth)) = pending.pop() {
            let manifest = manifests.get(&id).ok_or_else(|| missing(&dependency.key))?;
            let record = lock
                .packages()
                .get(&id)
                .ok_or_else(|| missing(&dependency.key))?;
            let first = seen.insert(id.clone());
            let source = if first {
                let mut source = record.source();
                if let Locked::Github { rev, .. } = record {
                    source.push('#');
                    source.push_str(rev.as_str());
                }
                Value::from(Shown(&source))
            } else {
                Value::from(Message::new(Id::AlreadyListed))
            };
            let profile = first
                .then(|| {
                    dependency.profile.as_ref().or_else(|| {
                        project.dependencies.iter().find_map(|dependency| {
                            (lock.dependency(&dependency.key) == Some(&id))
                                .then_some(dependency.profile.as_ref())
                                .flatten()
                        })
                    })
                })
                .flatten()
                .map(|profile| Message::new(Id::WithProfile).with("profile", Shown(profile)));
            lines.push(
                Message::new(Id::Listed)
                    .with("indent", "  ".repeat(depth))
                    .with(
                        "key",
                        (dependency.key != id.name.to_string()).then(|| {
                            Message::new(Id::AddedKey).with("key", Shown(&dependency.key))
                        }),
                    )
                    .with("package", id.name.to_string())
                    .with("version", id.version.to_string())
                    .with("source", source)
                    .with("profile", profile),
            );
            if first {
                for dependency in manifest.dependencies.iter().rev() {
                    let next = why::selected(dependency, lock, &chosen)
                        .ok_or_else(|| missing(&dependency.key))?;
                    pending.push((dependency, next, depth + 1));
                }
            }
        }
    }
    if lines.is_empty() {
        lines.push(Message::new(Id::UpToDate));
    }
    Ok(lines)
}
