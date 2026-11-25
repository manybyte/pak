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

use super::{
    ArchivePath, EntryKind, Error, Listed, Missing, Packed, PackingList, Placement, Problem,
    ProjectEntry, check, choose, choose_allowing_names, file_name, local_files,
};
use crate::manifest::{self, FilePath};

fn path(text: &str) -> ArchivePath {
    ArchivePath::parse(text).expect("test path parses")
}

fn manifest(text: &str) -> manifest::Manifest {
    manifest::parse(text)
        .expect("test manifest parses")
        .manifest
}

fn project(paths: &[&str]) -> Vec<ProjectEntry> {
    paths
        .iter()
        .map(|text| ProjectEntry {
            path: path(text),
            kind: EntryKind::File,
        })
        .collect()
}

fn link(text: &str) -> ProjectEntry {
    ProjectEntry {
        path: path(text),
        kind: EntryKind::Link,
    }
}

/// Each packed file as `source => archive path`, or just the path when it didn't move.
fn packed(selection: &[Packed]) -> Vec<String> {
    selection
        .iter()
        .map(|packed| {
            if packed.source == packed.archive_path {
                packed.source.to_string()
            } else {
                format!("{} => {}", packed.source, packed.archive_path)
            }
        })
        .collect()
}

fn problems(result: Result<Vec<Packed>, Error>) -> Vec<Problem> {
    result.expect_err("choosing fails").problems().to_vec()
}

#[test]
fn choose_packs_the_standard_folders_when_there_is_no_files() {
    let selection = choose(
        &manifest(r#"{ "pak": 1 }"#),
        &project(&[
            ".pak.json",
            "LICENSE",
            "README.md",
            "inc/nes/sys.inc",
            "build/lib/x.lib",
            "include/nes/sys.h",
            "notes.txt",
            "src/sys.s",
            "temp/scratch.o",
        ]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [
            ".pak.json",
            "LICENSE",
            "README.md",
            "inc/nes/sys.inc",
            "include/nes/sys.h",
            "src/sys.s",
        ]
    );
}

#[test]
fn choose_packs_only_files_and_every_profile() {
    let selection = choose(
        &manifest(
            r#"{
                "pak": 1,
                "files": ["inc", "include/", "./README.md", "LICENSE"],
                "profiles": {
                    "nrom": ["build/lib/libnes-nrom.lib", "cfg/libnes-nrom.cfg"],
                    "unrom": ["build/lib/libnes-unrom.lib", "cfg/libnes-unrom.cfg"],
                    "mmc1": ["build/lib/libnes-mmc1.lib"]
                }
            }"#,
        ),
        &project(&[
            ".pak.json",
            "LICENSE",
            "README.md",
            "inc/nes/sys.inc",
            "build/lib/libnes-mmc1.lib",
            "build/lib/libnes-nrom.lib",
            "build/lib/libnes-unrom.lib",
            "cfg/libnes-nrom.cfg",
            "cfg/libnes-unrom.cfg",
            "include/nes/sys.h",
            "src/sys.s",
            "temp/scratch.o",
        ]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [
            ".pak.json",
            "LICENSE",
            "README.md",
            "build/lib/libnes-mmc1.lib",
            "build/lib/libnes-nrom.lib",
            "build/lib/libnes-unrom.lib",
            "cfg/libnes-nrom.cfg",
            "cfg/libnes-unrom.cfg",
            "inc/nes/sys.inc",
            "include/nes/sys.h",
        ]
    );
}

#[test]
fn choose_always_packs_the_manifest() {
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": ["LICENSE"], "exclude": [".pak.json"] }"#),
        &project(&[".pak.json", "LICENSE"]),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "LICENSE"]);
}

#[test]
fn choose_packs_every_alternative() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": [[
                { "path": "lib/fx-cc65.lib", "for": "cc65" },
                { "path": "lib/fx-wla.lib" }
            ]] }"#,
        ),
        &project(&[".pak.json", "lib/fx-cc65.lib", "lib/fx-wla.lib"]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [".pak.json", "lib/fx-cc65.lib", "lib/fx-wla.lib"]
    );
}

#[test]
fn choose_moves_files_and_folders_with_to() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": [
                { "path": "build/out/fx.lib", "to": "lib/fx.lib" },
                { "path": "build/headers/", "to": "include/fx" }
            ] }"#,
        ),
        &project(&[
            ".pak.json",
            "build/headers/fx.h",
            "build/headers/sub/more.h",
            "build/out/fx.lib",
        ]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [
            ".pak.json",
            "build/headers/fx.h => include/fx/fx.h",
            "build/headers/sub/more.h => include/fx/sub/more.h",
            "build/out/fx.lib => lib/fx.lib",
        ]
    );
}

#[test]
fn choose_fails_when_two_files_share_a_path() {
    let result = choose(
        &manifest(
            r#"{ "pak": 1, "files": [{ "path": "build/out/fx.lib", "to": "lib/fx.lib" }, "lib"] }"#,
        ),
        &project(&[".pak.json", "build/out/fx.lib", "lib/fx.lib"]),
    );
    let problems = problems(result);
    assert_eq!(
        problems,
        [Problem::SamePlace {
            archive_path: path("lib/fx.lib"),
            sources: vec![
                Placement {
                    source: path("build/out/fx.lib"),
                    is_moved: true,
                },
                Placement {
                    source: path("lib/fx.lib"),
                    is_moved: false,
                },
            ],
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "2 files would land on lib/fx.lib:\n  build/out/fx.lib (to lib/fx.lib)\n  lib/fx.lib"
    );
}

#[test]
fn choose_leaves_out_what_never_ships() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": ["include", ".projrc", ".paks"], "exclude": ["*.bak"] }"#,
        ),
        &[
            project(&[
                ".pak.json",
                ".paks/shawn/x/x.inc",
                ".projrc",
                "include/.env",
                "include/demo.h",
                "include/demo.h.bak",
            ]),
            vec![link("include/link.h")],
        ]
        .concat(),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "include/demo.h"]);
}

#[test]
fn choose_never_packs_git_or_any_credential_file() {
    let names = [
        ".env",
        ".env.local",
        ".npmrc",
        ".netrc",
        "id_rsa",
        "id_ed25519",
        "server.pem",
        "SIGNING.KEY",
    ];
    let mut paths: Vec<String> = names.iter().map(|name| format!("keys/{name}")).collect();
    paths.push(".git/config".to_owned());
    paths.push(".pak.json".to_owned());
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": ["keys", ".git"] }"#),
        &project(&paths),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json"]);
}

#[test]
fn choose_never_packs_what_git_reads_as_git() {
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": [".GIT", "git~1", "src"] }"#),
        &project(&[
            ".GIT/config",
            "git~1/config",
            "src/.git./hooks/pre-commit",
            "src/a.c",
            ".pak.json",
        ]),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "src/a.c"]);
}

#[test]
fn choose_fails_when_folders_differ_only_by_case() {
    let result = choose(
        &manifest(r#"{ "pak": 1, "files": ["Include", "include"] }"#),
        &project(&["Include/a.h", "include/b.h", ".pak.json"]),
    );
    assert_eq!(
        problems(result),
        [Problem::CaseClash {
            paths: vec![path("Include"), path("include")]
        }]
    );
}

#[test]
fn exclude_without_a_slash_matches_the_name_anywhere() {
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": ["include", "lib"], "exclude": ["*.bak", "old/"] }"#),
        &project(&[
            ".pak.json",
            "include/a.h",
            "include/deep/b.h.bak",
            "lib/old/x.lib",
            "lib/x.lib",
        ]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [".pak.json", "include/a.h", "lib/x.lib"]
    );
}

#[test]
fn exclude_with_a_slash_matches_from_the_project_root() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": ["include", "src"], "exclude": ["include/**/*.bak", "/src/gen"] }"#,
        ),
        &project(&[
            ".pak.json",
            "include/a.h.bak",
            "include/deep/b.h.bak",
            "src/a.s.bak",
            "src/gen/table.s",
        ]),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "src/a.s.bak"]);
}

#[test]
fn choose_names_every_missing_file_and_where_it_is_listed() {
    let result = choose(
        &manifest(
            r#"{
                "pak": 1,
                "files": ["inc", "README.md"],
                "profiles": { "mmc1": ["build/lib/libnes-mmc1.lib"], "nrom": ["build/lib/libnes-nrom.lib"] }
            }"#,
        ),
        &project(&[".pak.json", "inc/nes/sys.inc", "build/lib/libnes-nrom.lib"]),
    );
    let problems = problems(result);
    assert_eq!(
        problems,
        [
            Problem::Missing(Missing {
                path: FilePath::parse("README.md").expect("test path parses"),
                listed: Listed::Files,
            }),
            Problem::Missing(Missing {
                path: FilePath::parse("build/lib/libnes-mmc1.lib").expect("test path parses"),
                listed: Listed::Profile("mmc1".to_owned()),
            }),
        ]
    );
    assert_eq!(
        problems[1].to_string(),
        "1 listed file is missing:\n  build/lib/libnes-mmc1.lib (in profile mmc1)"
    );
}

#[test]
fn choose_fails_when_paths_differ_only_by_case() {
    let result = choose(
        &manifest(r#"{ "pak": 1, "files": ["include"] }"#),
        &project(&[".pak.json", "include/Sys.h", "include/sys.h"]),
    );
    assert_eq!(
        problems(result),
        [Problem::CaseClash {
            paths: vec![path("include/Sys.h"), path("include/sys.h")],
        }]
    );
}

#[test]
fn choose_reports_an_exclude_pattern_that_is_not_a_glob() {
    let result = choose(
        &manifest(r#"{ "pak": 1, "files": ["include"], "exclude": ["include/[a"] }"#),
        &project(&[".pak.json", "include/a.h"]),
    );
    let problems = problems(result);
    assert!(
        matches!(&problems[..], [Problem::Pattern { pattern, .. }] if pattern == "include/[a"),
        "{problems:?}"
    );
}

#[test]
fn to_the_root_puts_a_file_at_the_archive_root() {
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": [{ "path": "build/fx.lib", "to": "./" }] }"#),
        &project(&[".pak.json", "build/fx.lib"]),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "build/fx.lib => fx.lib"]);
}

#[test]
fn to_cannot_move_a_file_into_a_place_that_never_ships() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": [{ "path": "notes.txt", "to": ".git/hooks/post-checkout" }] }"#,
        ),
        &project(&[".pak.json", "notes.txt"]),
    )
    .expect("chooses");
    assert_eq!(packed(&selection), [".pak.json"]);
}

#[test]
fn choose_gives_the_same_result_whatever_order_the_listing_is_in() {
    let text = r#"{ "pak": 1, "files": ["include", "LICENSE"], "exclude": ["*.bak"] }"#;
    let paths = [
        ".pak.json",
        "LICENSE",
        "include/a.h",
        "include/b.h",
        "include/c.h.bak",
    ];
    let mut reversed = paths;
    reversed.reverse();
    assert_eq!(
        choose(&manifest(text), &project(&paths)),
        choose(&manifest(text), &project(&reversed))
    );
}

#[test]
fn choose_skips_a_standard_folder_the_project_does_not_have_yet() {
    let selection = choose(
        &manifest(
            r#"{
                "pak": 1,
                "files": ["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"]
            }"#,
        ),
        &project(&[".pak.json", "LICENSE", "README.md", "include/nes/sys.h"]),
    )
    .expect("missing standard folders are skipped");
    assert_eq!(
        packed(&selection),
        [".pak.json", "LICENSE", "README.md", "include/nes/sys.h"]
    );
}

#[test]
fn the_project_root_can_be_written_as_a_dot() {
    let selection = choose(
        &manifest(r#"{ "pak": 1, "files": [".", { "path": "build/fx.lib", "to": "." }] }"#),
        &project(&[".pak.json", "build/fx.lib", "include/a.h"]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [
            ".pak.json",
            "build/fx.lib",
            "build/fx.lib => fx.lib",
            "include/a.h"
        ]
    );
}

#[test]
fn a_path_with_a_dot_or_empty_segment_inside_is_refused_when_read() {
    for to in ["out/./a.lib", "out//a.lib"] {
        let text = format!(r#"{{ "pak": 1, "files": [{{ "path": "a.lib", "to": "{to}" }}] }}"#);
        assert!(manifest::parse(&text).is_err(), "{to}");
    }
}

#[test]
fn local_files_names_each_dependency_on_a_pak_file() {
    let manifest = manifest(
        r#"{
            "pak": 1,
            "name": "@shawn/libgfx",
            "version": "0.1.0",
            "files": ["include"],
            "dependencies": {
                "libnes": { "pak": "file:../libnes/libnes.pak", "profile": "unrom" },
                "fx": { "pak": "github:shawn/fx" }
            }
        }"#,
    );
    let error = local_files(&manifest).expect_err("a .pak file dependency is named");
    assert_eq!(
        error.problems(),
        [Problem::FileDependency {
            package: "libgfx".to_owned(),
            path: manifest::DependencyPath::parse("../libnes/libnes.pak")
                .expect("test path parses"),
        }]
    );
    assert_eq!(
        error.to_string(),
        "libgfx depends on ../libnes/libnes.pak, a file only this machine has"
    );
    // Allowing local files is the author's call, so the other checks let it through.
    assert!(check(&manifest).is_ok());
    assert!(choose(&manifest, &project(&["include/x.h"])).is_ok());
    assert!(local_files(&manifest_without_local()).is_ok());
}

fn manifest_without_local() -> manifest::Manifest {
    manifest(r#"{ "pak": 1, "dependencies": { "fx": { "pak": "github:shawn/fx" } } }"#)
}

#[test]
fn file_name_is_the_package_name_without_its_owner() {
    let named = manifest(r#"{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1" }"#);
    let name = named.name.as_ref().expect("test manifest has a name");
    assert_eq!(file_name(name), "libnes.pak");
}

#[test]
fn check_passes_a_manifest_with_nothing_wrong() {
    assert!(check(&manifest(r#"{ "pak": 1, "exclude": ["*.bak"] }"#)).is_ok());
}

#[test]
fn choose_never_reads_a_pipe_or_device() {
    let mut listing = project(&["include/x.h"]);
    listing.push(ProjectEntry {
        path: path("include/pipe"),
        kind: EntryKind::Special,
    });
    let selection =
        choose(&manifest(r#"{ "pak": 1, "files": ["include"] }"#), &listing).expect("chooses");
    assert_eq!(packed(&selection), [".pak.json", "include/x.h"]);
}

#[test]
fn every_leading_dot_slash_is_dropped_from_a_listing() {
    let selection = choose(
        &manifest(
            r#"{ "pak": 1, "files": [{ "path": "././build/a.lib", "to": "././lib/a.lib" }] }"#,
        ),
        &project(&["build/a.lib"]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [".pak.json", "build/a.lib => lib/a.lib"]
    );
}

#[test]
fn wants_only_what_the_packing_list_can_reach() {
    let listed = PackingList::new(&manifest(
        r#"{ "pak": 1, "files": ["include", "build/lib/x.lib"], "profiles": { "a": ["cfg/a.cfg"] } }"#,
    ));
    for path in [
        ".pak.json",
        "include",
        "include/nes/sys.h",
        "build",
        "build/lib",
        "build/lib/x.lib",
        "cfg",
    ] {
        assert!(listed.wants(path), "{path}");
    }
    for path in [
        ".git",
        "temp",
        "build/obj",
        "build/lib/y.lib",
        "includes",
        "x.pak",
    ] {
        assert!(!listed.wants(path), "{path}");
    }
    let standard = PackingList::new(&manifest(r#"{ "pak": 1 }"#));
    assert!(standard.wants("src/sys.s"));
    assert!(!standard.wants("temp/a.o"));
    let everything = PackingList::new(&manifest(r#"{ "pak": 1, "files": ["./"] }"#));
    assert!(everything.wants("temp/a.o"));
    for path in [".git", ".paks", "keys/.env"] {
        assert!(!everything.wants(path), "{path}");
    }
}

#[test]
fn choose_fails_when_names_differ_only_by_how_an_accent_is_written() {
    let result = choose(
        &manifest(r#"{ "pak": 1, "files": ["include"] }"#),
        &project(&[".pak.json", "include/caf\u{e9}.h", "include/cafe\u{301}.h"]),
    );
    let problems = problems(result);
    assert_eq!(
        problems[0].to_string(),
        "include/cafe\u{301}.h and include/caf\u{e9}.h would be one file on macOS or Windows"
    );
    assert_eq!(
        problems,
        [Problem::CaseClash {
            paths: vec![path("include/cafe\u{301}.h"), path("include/caf\u{e9}.h")],
        }]
    );
}

#[test]
fn choose_fails_on_names_windows_keeps_for_devices() {
    let result = choose(
        &manifest(r#"{ "pak": 1, "files": ["include", "src"] }"#),
        &project(&[".pak.json", "include/con.h", "src/aux/a.c", "src/console.c"]),
    );
    let problems = problems(result);
    assert_eq!(
        problems,
        [
            Problem::Device {
                path: path("include/con.h")
            },
            Problem::Device {
                path: path("src/aux/a.c")
            },
        ]
    );
    assert_eq!(
        problems[0].to_string(),
        "include/con.h uses a name Windows keeps for a device"
    );
}

#[test]
fn choose_allowing_names_packs_clashing_and_device_names_with_a_warning_for_each() {
    let (selection, warnings) = choose_allowing_names(
        &manifest(r#"{ "pak": 1, "files": ["include"] }"#),
        &project(&[
            ".pak.json",
            "include/Sys.h",
            "include/sys.h",
            "include/con.h",
        ]),
    )
    .expect("chooses");
    assert_eq!(
        packed(&selection),
        [
            ".pak.json",
            "include/Sys.h",
            "include/con.h",
            "include/sys.h"
        ]
    );
    assert_eq!(
        warnings,
        [
            Problem::CaseClash {
                paths: vec![path("include/Sys.h"), path("include/sys.h")]
            },
            Problem::Device {
                path: path("include/con.h")
            },
        ]
    );
}

#[test]
fn choose_allowing_names_still_fails_on_every_other_problem() {
    let result = choose_allowing_names(
        &manifest(r#"{ "pak": 1, "files": ["include", "notes.txt"] }"#),
        &project(&[".pak.json", "include/Sys.h", "include/sys.h"]),
    );
    assert_eq!(
        result.expect_err("choosing fails").problems(),
        [Problem::Missing(Missing {
            path: FilePath::parse("notes.txt").expect("test path parses"),
            listed: Listed::Files,
        })]
    );
}

#[test]
fn choose_allowing_names_still_fails_on_a_file_that_is_also_a_folder() {
    let result = choose_allowing_names(
        &manifest(r#"{ "pak": 1, "files": [{ "path": "build/lib", "to": "lib" }, "lib"] }"#),
        &project(&[".pak.json", "build/lib", "lib/x.h"]),
    );
    assert_eq!(
        result.expect_err("choosing fails").problems(),
        [Problem::FileAndFolder { path: path("lib") }]
    );
}
