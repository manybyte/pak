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

//! A repository's version tags, pinned revisions and tag-to-manifest version checks.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;

use crate::manifest::{GITHUB_SOURCE, GitPin, GithubRepo, PackageName};
use crate::message::{Id, Message, ToMessage, display_as_message};
use crate::shown::Shown;

/// The caller's repository refs, with tags already peeled to commits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refs {
    /// The default branch's short name.
    pub default_branch: String,
    /// Tag names and their commit IDs, including nonversion tags.
    pub tags: BTreeMap<String, String>,
    /// Branch names and their commit IDs.
    pub branches: BTreeMap<String, String>,
    /// Other known commit IDs, including commits no advertised ref points to.
    pub commits: BTreeSet<String>,
}

/// A version tag, preserving its spelling and commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    /// The tag as the repository spells it.
    pub name: String,
    /// The version parsed from the tag.
    pub version: Version,
    /// The commit the tag points to.
    pub commit: String,
}

/// Version candidates for the resolver, or a ref already fixed by a pin or fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// All version tags, oldest first, retaining each spelling and commit.
    ///
    /// Pass these to [`crate::resolve::Known::add_tags`] and the requirement to
    /// [`crate::resolve::choose`], using `*` when no requirement was given. Map the chosen
    /// version back to the first matching tag, so equal versions use the first tag name.
    Versions(Vec<Tag>),
    /// The default branch, used only when the repository has no version tags.
    DefaultBranch {
        /// The branch to follow on update.
        branch: String,
        /// The branch's commit for this install.
        commit: String,
    },
    /// An explicit `#` pin, installed by commit rather than by version.
    Rev {
        /// The tag, branch or commit the dependency pins.
        reference: String,
        /// The one commit it resolves to.
        commit: String,
    },
}

/// Why a ref could not be selected or its manifest version did not match.
pub type Error = crate::problems::Problems<Problem>;

/// A failure selecting a ref or checking a version tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// No supplied ref or known commit resolves the revision.
    UnknownRev {
        /// The repository.
        repo: GithubRepo,
        /// The unresolved revision.
        revision: String,
    },
    /// A commit prefix resolves to more than one known commit.
    AmbiguousRev {
        /// The repository.
        repo: GithubRepo,
        /// The ambiguous revision.
        revision: String,
    },
    /// A version tag and the manifest at its commit disagree.
    TagVersion {
        /// The package named by the manifest.
        package: PackageName,
        /// The tag as the repository spells it.
        tag: String,
        /// The version the manifest gives.
        version: Version,
    },
}

impl ToMessage for Problem {
    fn to_message(&self) -> Message {
        match self {
            Self::UnknownRev { repo, revision } => Message::new(Id::NoRevision)
                .with("repo", format!("{GITHUB_SOURCE}{repo}"))
                .with("revision", Shown(revision)),
            Self::AmbiguousRev { repo, revision } => Message::new(Id::RevisionAmbiguous)
                .with("repo", format!("{GITHUB_SOURCE}{repo}"))
                .with("revision", Shown(revision)),
            Self::TagVersion {
                package,
                tag,
                version,
            } => Message::new(Id::TagHolds)
                .with("package", package.name())
                .with("tag", Shown(tag))
                .with("version", version.to_string()),
        }
    }
}

display_as_message!(Problem);

/// Lists version tags oldest first, breaking equal-version ties by tag name.
#[must_use]
pub fn version_tags(refs: &Refs) -> Vec<Tag> {
    let mut tags: Vec<Tag> = refs
        .tags
        .iter()
        .filter_map(|(name, commit)| {
            Some(Tag {
                name: name.clone(),
                version: tag_version(name)?,
                commit: commit.clone(),
            })
        })
        .collect();
    tags.sort_by(|left, right| {
        left.version
            .cmp(&right.version)
            .then_with(|| left.name.cmp(&right.name))
    });
    tags
}

/// Supplies version candidates, resolves an explicit pin, or follows the untagged default branch.
///
/// Requirements leave every version tag for the resolver, including prereleases. Tags precede
/// same-named branches for explicit pins. Commit pins must resolve among the supplied known commits,
/// including tag and branch targets. Abbreviations need at least four hexadecimal digits.
///
/// # Errors
///
/// Returns an unknown revision or an ambiguous commit prefix.
pub fn choose(repo: &GithubRepo, refs: &Refs, pin: Option<&GitPin>) -> Result<Choice, Error> {
    if let Some(GitPin::Rev(revision)) = pin {
        return revision_commit(repo, refs, revision).map(|commit| Choice::Rev {
            reference: revision.clone(),
            commit,
        });
    }
    let tags = version_tags(refs);
    if tags.is_empty() && pin.is_none() {
        let commit = refs
            .branches
            .get(&refs.default_branch)
            .ok_or_else(|| unknown_revision(repo, &refs.default_branch))?;
        return Ok(Choice::DefaultBranch {
            branch: refs.default_branch.clone(),
            commit: commit.clone(),
        });
    }
    Ok(Choice::Versions(tags))
}

fn unknown_revision(repo: &GithubRepo, revision: &str) -> Error {
    Problem::UnknownRev {
        repo: repo.clone(),
        revision: revision.to_owned(),
    }
    .into()
}

fn revision_commit(repo: &GithubRepo, refs: &Refs, revision: &str) -> Result<String, Error> {
    if let Some(commit) = refs
        .tags
        .get(revision)
        .or_else(|| refs.branches.get(revision))
    {
        return Ok(commit.clone());
    }
    let commits: BTreeSet<&str> = refs
        .tags
        .values()
        .chain(refs.branches.values())
        .chain(refs.commits.iter())
        .map(String::as_str)
        .collect();
    if commits.contains(revision) {
        return Ok(revision.to_owned());
    }
    if revision.len() < 4 || !revision.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(unknown_revision(repo, revision));
    }
    let mut matches = commits
        .into_iter()
        .filter(|commit| commit.starts_with(revision));
    let Some(commit) = matches.next() else {
        return Err(unknown_revision(repo, revision));
    };
    if matches.next().is_some() {
        return Err(Problem::AmbiguousRev {
            repo: repo.clone(),
            revision: revision.to_owned(),
        }
        .into());
    }
    Ok(commit.to_owned())
}

fn tag_version(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}

/// Checks a version tag against the version read from its commit's manifest.
///
/// A nonversion tag imposes no version check.
///
/// # Errors
///
/// Returns the package, tag and manifest version when the versions differ.
pub fn check_tag(package: &PackageName, tag: &str, version: &Version) -> Result<(), Error> {
    if tag_version(tag).is_some_and(|tagged| tagged != *version) {
        return Err(Problem::TagVersion {
            package: package.clone(),
            tag: tag.to_owned(),
            version: version.clone(),
        }
        .into());
    }
    Ok(())
}
