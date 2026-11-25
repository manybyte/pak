// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
// Co-author:      Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Shawn Bullock
// Copyright (c) 2026 Abhishek Mallepalli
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

use super::{Choice, Refs, Tag, check_tag, choose, version_tags};
use crate::manifest::{GitPin, GithubRepo, PackageName};
use semver::Version;

fn version(text: &str) -> Version {
    Version::parse(text).expect("valid test version")
}

fn repo(name: &str) -> GithubRepo {
    GithubRepo::parse(name).expect("valid test repo")
}

fn refs(tags: &[(&str, &str)], branches: &[(&str, &str)], default: &str) -> Refs {
    Refs {
        default_branch: default.to_owned(),
        tags: tags
            .iter()
            .map(|(name, commit)| (name.to_string(), commit.to_string()))
            .collect(),
        branches: branches
            .iter()
            .map(|(name, commit)| (name.to_string(), commit.to_string()))
            .collect(),
        commits: std::collections::BTreeSet::new(),
    }
}

fn tag(name: &str, number: &str, commit: &str) -> Tag {
    Tag {
        name: name.to_owned(),
        version: version(number),
        commit: commit.to_owned(),
    }
}

#[test]
fn version_tags_accept_both_spellings_and_ignore_nonversions_and_branches() {
    let refs = refs(
        &[
            ("v1.2.0", "1a2b3c4"),
            ("1.3.0", "2b3c4d5"),
            ("release-3", "3c4d5e6"),
            ("v1.2", "4d5e6f7"),
            ("V1.4.0", "5e6f7a8"),
            ("vv1.5.0", "6f7a8b9"),
        ],
        &[("2.0.0", "7a8b9c0")],
        "2.0.0",
    );
    assert_eq!(
        version_tags(&refs),
        vec![
            tag("v1.2.0", "1.2.0", "1a2b3c4"),
            tag("1.3.0", "1.3.0", "2b3c4d5")
        ]
    );
}

#[test]
fn no_version_tags_falls_back_to_the_named_default_branch() {
    let refs = refs(
        &[("release-3", "5e6f7a8")],
        &[("trunk", "6a7b8c9"), ("main", "5e6f7a8")],
        "trunk",
    );
    assert_eq!(
        choose(&repo("manybyte/famistudio"), &refs, None).unwrap(),
        Choice::DefaultBranch {
            branch: "trunk".to_owned(),
            commit: "6a7b8c9".to_owned()
        }
    );
}

#[test]
fn a_pin_resolves_a_nonversion_tag_even_when_versions_exist() {
    let refs = refs(
        &[("release-3", "5e6f7a8"), ("v1.0.0", "6a7b8c9")],
        &[],
        "main",
    );
    assert_eq!(
        choose(
            &repo("manybyte/famistudio"),
            &refs,
            Some(&GitPin::Rev("release-3".to_owned()))
        )
        .unwrap(),
        Choice::Rev {
            reference: "release-3".to_owned(),
            commit: "5e6f7a8".to_owned()
        }
    );
}

#[test]
fn a_pin_resolves_a_branch_even_when_its_name_is_a_version() {
    let refs = refs(&[("v1.0.0", "5e6f7a8")], &[("1.2.0", "6a7b8c9")], "1.2.0");
    assert_eq!(
        choose(
            &repo("manybyte/libnes"),
            &refs,
            Some(&GitPin::Rev("1.2.0".to_owned()))
        )
        .unwrap(),
        Choice::Rev {
            reference: "1.2.0".to_owned(),
            commit: "6a7b8c9".to_owned()
        }
    );
}

#[test]
fn a_pin_resolves_a_known_commit_without_an_advertised_ref() {
    let mut refs = refs(&[], &[], "main");
    refs.commits
        .insert("a1b2c3d4e5f678901234567890123456789012345".to_owned());
    assert_eq!(
        choose(
            &repo("manybyte/libnes"),
            &refs,
            Some(&GitPin::Rev(
                "a1b2c3d4e5f678901234567890123456789012345".to_owned()
            ))
        )
        .unwrap(),
        Choice::Rev {
            reference: "a1b2c3d4e5f678901234567890123456789012345".to_owned(),
            commit: "a1b2c3d4e5f678901234567890123456789012345".to_owned()
        }
    );
}

#[test]
fn a_commit_prefix_resolves_once_even_when_several_refs_share_it() {
    let refs = refs(&[("v1.0.0", "a1b2c3d4")], &[("main", "a1b2c3d4")], "main");
    assert_eq!(
        choose(
            &repo("manybyte/libnes"),
            &refs,
            Some(&GitPin::Rev("a1b2c3".to_owned()))
        )
        .unwrap(),
        Choice::Rev {
            reference: "a1b2c3".to_owned(),
            commit: "a1b2c3d4".to_owned()
        }
    );
}

#[test]
fn an_ambiguous_commit_prefix_fails_instead_of_guessing() {
    let refs = refs(&[("v1.0.0", "a1b2c3d4")], &[("main", "a1b2c3e5")], "main");
    let error = choose(
        &repo("manybyte/libnes"),
        &refs,
        Some(&GitPin::Rev("a1b2c3".to_owned())),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "github:manybyte/libnes has more than one commit starting a1b2c3; give more of it"
    );
}

#[test]
fn a_tag_takes_precedence_over_a_branch_with_the_same_pin() {
    let refs = refs(
        &[("release", "1a2b3c4")],
        &[("release", "2b3c4d5")],
        "release",
    );
    assert_eq!(
        choose(
            &repo("manybyte/libnes"),
            &refs,
            Some(&GitPin::Rev("release".to_owned()))
        )
        .unwrap(),
        Choice::Rev {
            reference: "release".to_owned(),
            commit: "1a2b3c4".to_owned()
        }
    );
}

#[test]
fn an_unknown_pin_fails_and_escapes_untrusted_text() {
    let error = choose(
        &repo("manybyte/libnes"),
        &Refs::default(),
        Some(&GitPin::Rev("missing\n\u{202e}".to_owned())),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "github:manybyte/libnes has no missing\\u{a}\\u{202e}"
    );
}

#[test]
fn an_empty_pin_does_not_match_every_commit() {
    let refs = refs(&[], &[("main", "5e6f7a8")], "main");
    let error = choose(
        &repo("manybyte/libnes"),
        &refs,
        Some(&GitPin::Rev(String::new())),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "github:manybyte/libnes has no ");
}

#[test]
fn a_missing_default_branch_is_reported_without_using_a_same_named_tag() {
    let refs = refs(&[("main", "5e6f7a8")], &[], "main");
    let error = choose(&repo("manybyte/libnes"), &refs, None).unwrap_err();
    assert_eq!(error.to_string(), "github:manybyte/libnes has no main");
}

#[test]
fn the_mismatched_tag_story_names_the_package_tag_and_manifest_version() {
    let error = check_tag(
        &PackageName::parse("@manybyte/libsnd").unwrap(),
        "v1.2.0",
        &version("1.3.0"),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "libsnd tag v1.2.0 holds version 1.3.0");
    let error = check_tag(
        &PackageName::parse("@manybyte/libnes").unwrap(),
        "v1.2.0",
        &version("1.3.0"),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "libnes tag v1.2.0 holds version 1.3.0");
}

#[test]
fn tag_validation_accepts_both_version_spellings_and_nonversion_pins() {
    let name = PackageName::parse("@manybyte/libnes").unwrap();
    assert_eq!(check_tag(&name, "v1.2.0", &version("1.2.0")), Ok(()));
    assert_eq!(check_tag(&name, "1.2.0", &version("1.2.0")), Ok(()));
    assert_eq!(check_tag(&name, "release-3", &version("4.4.1")), Ok(()));
}
