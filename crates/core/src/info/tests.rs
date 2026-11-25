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

use super::{github, installed, report};
use crate::lock::{Lock, Locked, NonEmpty, PackageVersion, Version};
use crate::manifest::{self, GitPin, GithubRepo};
use crate::pack;
use crate::paks::Location;
use crate::tags::Refs;

fn refs() -> Refs {
    Refs {
        default_branch: "main".to_owned(),
        branches: [("main".to_owned(), "ddddddd".to_owned())].into(),
        tags: [
            ("v1.0.0".to_owned(), "aaaaaaa".to_owned()),
            ("1.0.0".to_owned(), "aaaaaaa".to_owned()),
            ("v1.2.0".to_owned(), "bbbbbbb".to_owned()),
            ("v2.0.0-beta.1".to_owned(), "ccccccc".to_owned()),
        ]
        .into(),
        ..Refs::default()
    }
}

#[test]
fn metadata_shows_versions_tags_license_profiles_and_declared_files() {
    let manifest = manifest::parse(
        r#"{"pak":1,"name":"@acme/lib","version":"1.2.0",
        "license":"MIT","tags":["nes","ca65"],
        "files":["inc",{"path":"build/lib.a","to":"lib/lib.a"}],
        "profiles":{"release":[["fast.a","small.a"]],"debug":["debug.a"]}}"#,
    )
    .unwrap()
    .manifest;
    let lines: Vec<_> = report(
        &manifest,
        &[
            Version::parse("1.2.0").unwrap(),
            Version::parse("1.0.0").unwrap(),
            Version::parse("1.2.0").unwrap(),
        ],
    )
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        lines,
        [
            "inspected @acme/lib 1.2.0",
            "versions: 1.0.0, 1.2.0",
            "tags: nes, ca65",
            "license: MIT",
            "profiles: release, debug",
            "files: inc, build/lib.a (to lib/lib.a)",
            "files (profile release): fast.a, small.a",
            "files (profile debug): debug.a",
        ]
    );
}

#[test]
fn omitted_metadata_and_standard_files_are_explicit() {
    let manifest = manifest::parse(r#"{"pak":1}"#).unwrap().manifest;
    let lines: Vec<_> = report(&manifest, &[])
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        [
            "inspected not specified not specified",
            "versions: none",
            "tags: none",
            "license: not specified",
            "profiles: none",
            "files: include, inc, lib, src, assets, docs, README.md, LICENSE",
        ]
    );
}

#[test]
fn explicit_empty_files_and_hostile_profile_names_are_preserved_safely() {
    let manifest = manifest::parse(r#"{"pak":1,"files":[],"profiles":{"x\n\u001b":[]}}"#)
        .unwrap()
        .manifest;
    let lines: Vec<_> = report(&manifest, &[])
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        lines,
        [
            "inspected not specified not specified",
            "versions: none",
            "tags: none",
            "license: not specified",
            r"profiles: x\u{a}\u{1b}",
            "files: none",
            r"files (profile x\u{a}\u{1b}): none",
        ]
    );
}

#[test]
fn github_selects_the_newest_stable_version_and_first_equal_tag() {
    let repo = GithubRepo::parse("acme/lib").unwrap();
    let picked = github(&repo, &refs(), None).unwrap();
    assert!(
        matches!(picked, Location::Github { reference, rev, is_tag: true, .. }
        if reference == "v1.2.0" && rev.as_str() == "bbbbbbb")
    );
    let pin = GitPin::Requirement(semver::VersionReq::parse("=1.0.0").unwrap());
    assert!(
        matches!(github(&repo, &refs(), Some(&pin)).unwrap(), Location::Github { reference, .. }
        if reference == "1.0.0")
    );
}

#[test]
fn github_ranges_can_choose_prereleases_and_revision_pins_use_the_named_commit() {
    let repo = GithubRepo::parse("acme/lib").unwrap();
    let pin = GitPin::Requirement(semver::VersionReq::parse("2.0.0-beta.1").unwrap());
    assert!(
        matches!(github(&repo, &refs(), Some(&pin)).unwrap(), Location::Github { rev, .. }
        if rev.as_str() == "ccccccc")
    );
    let pin = GitPin::Rev("main".to_owned());
    assert!(
        matches!(github(&repo, &refs(), Some(&pin)).unwrap(), Location::Github { rev, is_tag: false, .. }
        if rev.as_str() == "ddddddd")
    );
}

#[test]
fn an_untagged_repo_uses_its_default_branch() {
    let repo = GithubRepo::parse("acme/lib").unwrap();
    let mut refs = refs();
    refs.tags.clear();
    assert!(
        matches!(github(&repo, &refs, None).unwrap(), Location::Github { reference, rev, fallback: true, .. }
        if reference == "main" && rev.as_str() == "ddddddd")
    );
}

#[test]
fn missing_versions_and_revisions_fail_without_falling_back() {
    let repo = GithubRepo::parse("acme/lib").unwrap();
    let pin = GitPin::Requirement(semver::VersionReq::parse("9").unwrap());
    assert!(
        github(&repo, &refs(), Some(&pin)).is_err(),
        "a missing range must fail"
    );
    let pin = GitPin::Rev("absent".to_owned());
    assert!(
        github(&repo, &refs(), Some(&pin)).is_err(),
        "a missing revision must fail"
    );
}

#[test]
fn installed_names_show_all_versions_and_aliases_pick_their_locked_copy() {
    let mut lock = Lock::default();
    let old = PackageVersion::parse("@acme/lib@1.0.0").unwrap();
    let new = PackageVersion::parse("@acme/lib@1.2.0").unwrap();
    lock.insert(
        old.clone(),
        Locked::Registry {
            cksum: pack::cksum(&[]),
            installed: None,
        },
    );
    lock.insert(
        new.clone(),
        Locked::Registry {
            cksum: pack::cksum(&[]),
            installed: None,
        },
    );
    lock.alias(NonEmpty::new("lib").unwrap(), new.clone())
        .unwrap();
    assert_eq!(installed(&lock, "@acme/lib").unwrap(), [&old, &new]);
    assert_eq!(installed(&lock, "lib").unwrap(), [&new]);
    assert!(
        installed(&lock, "absent").is_err(),
        "a missing installed name must fail"
    );
}
