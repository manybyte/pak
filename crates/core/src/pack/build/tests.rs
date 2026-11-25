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

use super::{ProfileError, build};
use crate::manifest::{self, Manifest};
use crate::pack::ArchivePath;

fn path(text: &str) -> ArchivePath {
    ArchivePath::parse(text).unwrap()
}

fn manifest(text: &str) -> Manifest {
    manifest::parse(text).unwrap().manifest
}

fn archive(paths: &[&str]) -> Vec<ArchivePath> {
    paths.iter().map(|text| path(text)).collect()
}

fn listed(
    manifest: &Manifest,
    profile: Option<&str>,
    paths: &[&str],
) -> Vec<(String, Option<String>)> {
    let archive = archive(paths);
    let archive: Vec<&ArchivePath> = archive.iter().collect();
    build(manifest, profile, &Manifest::default(), &archive)
        .unwrap()
        .listed
        .into_iter()
        .map(|(path, kind)| (path.to_string(), kind))
        .collect()
}

fn of(path: &str, kind: Option<&str>) -> (String, Option<String>) {
    (path.to_owned(), kind.map(str::to_owned))
}

#[test]
fn listed_gives_files_first_then_the_profile_each_with_its_kind_by_ending() {
    let manifest = manifest(
        r#"{ "pak": 1, "files": ["lib", "README.md"],
            "profiles": { "nrom": ["cfg/nrom.cfg"], "unrom": ["cfg/unrom.cfg"] } }"#,
    );
    let paths = [
        ".pak.json",
        "README.md",
        "cfg/nrom.cfg",
        "cfg/unrom.cfg",
        "lib/libnes.lib",
        "lib/libnes.dbg",
    ];
    assert_eq!(
        listed(&manifest, Some("unrom"), &paths),
        [
            of("lib/libnes.dbg", Some("dbg")),
            of("lib/libnes.lib", Some("lib")),
            of("README.md", None),
            of("cfg/unrom.cfg", Some("cfg")),
        ]
    );
}

#[test]
fn kind_by_ending_ignores_case() {
    let manifest = manifest(r#"{ "pak": 1, "files": ["lib", "inc"] }"#);
    assert_eq!(
        listed(
            &manifest,
            None,
            &[".pak.json", "inc/NES.INC", "lib/NES.LIB"]
        ),
        [
            of("lib/NES.LIB", Some("lib")),
            of("inc/NES.INC", Some("include"))
        ]
    );
}

#[test]
fn a_package_kinds_come_before_the_ones_pak_knows() {
    let manifest = manifest(
        r#"{ "pak": 1, "files": ["lib", "snd"], "kinds": { "music": [".A"], "chr": [".chr"] } }"#,
    );
    assert_eq!(
        listed(
            &manifest,
            None,
            &[".pak.json", "lib/libnes.lib", "snd/song.a", "snd/tiles.chr"]
        ),
        [
            of("lib/libnes.lib", Some("lib")),
            of("snd/song.a", Some("music")),
            of("snd/tiles.chr", Some("chr")),
        ]
    );
}

#[test]
fn a_kind_a_file_declares_wins_over_its_ending() {
    let manifest = manifest(r#"{ "pak": 1, "files": [{ "path": "snd", "kind": "music" }] }"#);
    assert_eq!(
        listed(&manifest, None, &[".pak.json", "snd/song.lib"]),
        [of("snd/song.lib", Some("music"))]
    );
}

#[test]
fn of_kind_takes_any_of_the_kinds_given() {
    let manifest = manifest(r#"{ "pak": 1, "files": ["lib", "cfg"] }"#);
    let archive = archive(&[
        ".pak.json",
        "cfg/nrom.cfg",
        "lib/libnes.lib",
        "lib/libnes.dbg",
    ]);
    let archive: Vec<&ArchivePath> = archive.iter().collect();
    let build = build(&manifest, None, &Manifest::default(), &archive).unwrap();
    let found: Vec<&str> = build
        .of_kind(&["lib", "cfg"])
        .map(ArchivePath::as_str)
        .collect();
    assert_eq!(found, ["lib/libnes.lib", "cfg/nrom.cfg"]);
    assert_eq!(build.of_kind(&["libs"]).count(), 0);
}

#[test]
fn build_fails_when_a_package_with_profiles_gets_none_or_an_unknown_one() {
    let with_profiles = manifest(
        r#"{ "pak": 1, "name": "@manybyte/libnes", "profiles": { "nrom": [], "unrom": [] } }"#,
    );
    let without = manifest(r#"{ "pak": 1, "name": "@manybyte/libsnd" }"#);
    let failure = |manifest: &Manifest, profile| {
        build(manifest, profile, &Manifest::default(), &[]).unwrap_err()
    };
    assert_eq!(
        failure(&with_profiles, None).to_string(),
        "libnes needs a profile: nrom, unrom"
    );
    assert_eq!(
        failure(&with_profiles, Some("mmc1")).to_string(),
        "libnes has no profile mmc1; its profiles are nrom and unrom"
    );
    assert_eq!(
        failure(&without, Some("nrom")),
        ProfileError::Unknown {
            package: "libsnd".to_owned(),
            profile: "nrom".to_owned(),
            profiles: Vec::new(),
        }
    );
    assert_eq!(
        failure(&without, Some("nrom")).to_string(),
        "libsnd has no profiles, so it can't use profile nrom"
    );
}

#[test]
fn an_alternative_for_a_name_the_project_glossary_matches_is_taken() {
    let package = manifest(
        r#"{ "pak": 1, "files": [[
            { "path": "lib/libnes-ca65.lib", "for": "ca65@2.19" },
            "lib/libnes.lib"
        ]] }"#,
    );
    let project = manifest(
        r#"{ "pak": 1, "compatibility": ["cc65@2.19"], "glossary": { "cc65": ["ca65"] } }"#,
    );
    let without = manifest(r#"{ "pak": 1, "compatibility": ["cc65@2.19"] }"#);
    let archive = archive(&[".pak.json", "lib/libnes-ca65.lib", "lib/libnes.lib"]);
    let archive: Vec<&ArchivePath> = archive.iter().collect();
    let taken = |project: &Manifest| -> Vec<String> {
        build(&package, None, project, &archive)
            .unwrap()
            .listed
            .into_iter()
            .map(|(path, _)| path.to_string())
            .collect()
    };
    assert_eq!(taken(&project), ["lib/libnes-ca65.lib"]);
    assert_eq!(taken(&without), ["lib/libnes.lib"]);
}
