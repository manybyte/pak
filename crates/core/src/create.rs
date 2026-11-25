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

//! Template source spellings and the one commit a GitHub template copies.

use crate::manifest::{self, GitPin, GithubRepo, Source as DependencySource};
use crate::message::{Id, Message, ToMessage, display_as_message};
use crate::pack::ArchivePath;
use crate::shown::Shown;
use crate::tags::{self, Refs};

/// Whether a template path is inside the folder installation will write on any supported filesystem.
#[must_use]
pub fn is_install_path(path: &str) -> bool {
    crate::fsname::fold(path.split(['/', '\\']).next().unwrap_or_default())
        == crate::init::INSTALL_FOLDER
}

/// A template folder on this machine or at one repository revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A folder on this machine, absolute or relative to the caller.
    Local(String),
    /// A repository root or a folder inside it, with an optional revision.
    Github {
        /// The repository to read.
        repo: GithubRepo,
        /// The folder inside it; `None` copies the root.
        folder: Option<ArchivePath>,
        /// The tag, branch or commit, when supplied.
        revision: Option<String>,
    },
}

/// Why a template source cannot be read.
pub type Error = crate::problems::Problems<Problem>;

/// A template source or revision that cannot identify one folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The source does not name a folder safely.
    Source(String),
    /// Registry templates are deferred beyond v1.
    Registry(String),
    /// Both a branch and a tag have this name.
    BothRefs {
        /// The repository.
        repo: GithubRepo,
        /// The ambiguous name.
        revision: String,
    },
    /// The existing ref resolver could not find one commit.
    Revision(tags::Problem),
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::Source(source) => Message::new(Id::TemplateSource).with("source", Shown(source)),
            Self::Registry(source) => {
                Message::new(Id::TemplateRegistry).with("source", Shown(source))
            }
            Self::BothRefs { repo, revision } => Message::new(Id::TemplateBothRefs)
                .with("repo", repo.to_string())
                .with("revision", Shown(revision)),
            Self::Revision(problem) => problem.to_message(),
        }
    }
}

display_as_message!(Problem);

/// Reads a local folder or `github:owner/repo[/folder][#rev]`.
///
/// # Errors
/// Returns an invalid source or the deferred registry source.
pub fn source(argument: &str) -> Result<Source, Error> {
    if argument.starts_with('@') {
        return Err(Problem::Registry(argument.to_owned()).into());
    }
    let invalid = || Error::from(Problem::Source(argument.to_owned()));
    if argument.is_empty() || argument.chars().any(char::is_control) {
        return Err(invalid());
    }
    let Some(github) = argument.strip_prefix("github:") else {
        return Ok(Source::Local(argument.to_owned()));
    };
    let (path, revision) = github
        .split_once('#')
        .map_or((github, None), |(path, revision)| (path, Some(revision)));
    let mut parts = path.splitn(3, '/');
    let repository = format!(
        "{}/{}",
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default()
    );
    let folder = parts
        .next()
        .map(ArchivePath::parse)
        .transpose()
        .map_err(|_| invalid())?;
    let dependency = revision.map_or_else(
        || format!("github:{repository}"),
        |revision| format!("github:{repository}#{revision}"),
    );
    let DependencySource::Github { repo, pin } =
        manifest::github_argument(&dependency).map_err(|_| invalid())?
    else {
        return Err(invalid());
    };
    let revision = match pin {
        Some(GitPin::Rev(revision)) => Some(revision),
        None => None,
        Some(GitPin::Requirement(_)) => return Err(invalid()),
    };
    Ok(Source::Github {
        repo,
        folder,
        revision,
    })
}

/// Resolves a template revision, defaulting to the latest default-branch commit.
///
/// # Errors
/// Returns a missing or ambiguous ref, including names shared by a tag and branch.
pub fn commit(repo: &GithubRepo, refs: &Refs, revision: Option<&str>) -> Result<String, Error> {
    let Some(revision) = revision else {
        return refs
            .branches
            .get(&refs.default_branch)
            .cloned()
            .ok_or_else(|| {
                Problem::Revision(tags::Problem::UnknownRev {
                    repo: repo.clone(),
                    revision: refs.default_branch.clone(),
                })
                .into()
            });
    };
    if refs.tags.contains_key(revision) && refs.branches.contains_key(revision) {
        return Err(Problem::BothRefs {
            repo: repo.clone(),
            revision: revision.to_owned(),
        }
        .into());
    }
    let pin = GitPin::Rev(revision.to_owned());
    match tags::choose(repo, refs, Some(&pin)) {
        Ok(tags::Choice::Rev { commit, .. }) => Ok(commit),
        Ok(_) => unreachable!("an explicit revision always selects one commit"),
        Err(error) => Err(crate::problems::Problems::new(
            error
                .problems()
                .iter()
                .cloned()
                .map(Problem::Revision)
                .collect(),
        )),
    }
}
