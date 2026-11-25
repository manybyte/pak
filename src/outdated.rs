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

//! `pak outdated`: reads available releases and local builds without changing the project.

use std::collections::BTreeMap;
use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::lock::{Locked, Version};
use pak_core::manifest::{GitPin, Source};
use pak_core::message::{Id, Message};
use pak_core::outdated;
use pak_core::paks::{self, Location};

use crate::github::Reader;
use crate::output::{self, Failure};
use crate::{install, lockfile, project};

/// Reports each direct dependency with a newer release, ref or rebuilt local source.
pub fn run(root: &Path) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let project = parsed.manifest;
    let lock = lockfile::read(root)?.unwrap_or_default();
    let reader = Reader::new();
    let mut repositories = BTreeMap::new();
    let mut lines = Vec::new();
    for dependency in &project.dependencies {
        let (current, record) =
            outdated::installed(dependency, &lock).map_err(|error| failure(&error))?;
        if !root
            .join(INSTALL_FOLDER)
            .join(paks::folder(&current.name, &current.version).as_str())
            .is_dir()
        {
            return Err(failure(
                &outdated::Problem::NotInstalled(dependency.key.clone()).into(),
            ));
        }
        let line = match &dependency.source {
            Source::Github { repo, pin } => {
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    repositories.entry(repo.clone())
                {
                    entry.insert(reader.refs(repo)?);
                }
                let refs = repositories
                    .get_mut(repo)
                    .expect("the repository was just read");
                if let Locked::Github { rev, .. } = record {
                    refs.commits.insert(rev.to_string());
                }
                if let Some(GitPin::Rev(revision)) = pin
                    && Version::is_commit(revision)
                    && pak_core::tags::choose(repo, refs, pin.as_ref()).is_err()
                    && let Some(commit) = reader.commit(repo, revision)?
                {
                    refs.commits.insert(commit);
                }
                outdated::github(dependency, current, repo, pin.as_ref(), refs)
            }
            Source::File { path } | Source::Path { path, .. } => {
                let location = match dependency.source {
                    Source::File { .. } => Location::File(path.clone()),
                    _ => Location::Folder(path.clone()),
                };
                let package = install::read_local(root, &location, dependency.profile.as_deref())?;
                outdated::local(dependency, &project, current, record, package)
            }
            Source::Registry { name, .. } => {
                return Err(Failure::new(
                    Message::new(Id::LocalOnly).with("source", name.to_string()),
                ));
            }
        }
        .map_err(|error| failure(&error))?;
        lines.extend(line);
    }
    if lines.is_empty() {
        lines.push(Message::new(Id::UpToDate));
    }
    for line in lines {
        output::done(&line);
    }
    Ok(())
}

fn failure(error: &outdated::Error) -> Failure {
    let step = error.problems().iter().find_map(outdated::Problem::resolve);
    let failure = Failure::many(error.messages());
    match step {
        Some(step) => failure.resolve(step),
        None => failure,
    }
}
