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

use std::collections::BTreeMap;

use crate::fields::Shape;
use crate::manifest::{
    Alternative, Compatibility, Dependency, DependencyPath, Entry, File, FilePath, GitPin,
    GithubRepo, Main, NameError, PackageName, Parsed, PathError, ProblemKind, Source, WarningKind,
    parse,
};

fn read(text: &str) -> Parsed {
    parse(text).expect("manifest should parse")
}

fn problems(text: &str) -> Vec<(String, ProblemKind)> {
    parse(text)
        .expect_err("manifest should fail")
        .problems()
        .iter()
        .map(|problem| (problem.field().to_owned(), problem.kind().clone()))
        .collect()
}

fn problem(field: &str, kind: ProblemKind) -> Vec<(String, ProblemKind)> {
    vec![(field.to_owned(), kind)]
}

fn path_problem(field: &str, error: PathError, path: &str) -> (String, ProblemKind) {
    (field.to_owned(), ProblemKind::Path(error, path.to_owned()))
}

fn path(text: &str) -> FilePath {
    FilePath::parse(text).expect("valid path")
}

fn file(text: &str) -> File {
    File {
        path: path(text),
        kind: None,
        to: None,
    }
}

fn name(text: &str) -> PackageName {
    PackageName::parse(text).expect("valid name")
}

fn requirement(text: &str) -> semver::VersionReq {
    semver::VersionReq::parse(text).expect("valid requirement")
}

#[test]
fn parse_returns_the_manifest_and_its_warnings() {
    let parsed = read(r#"{ "pak": 1, "name": "@shawn/libnes", "flavor": "x" }"#);
    assert_eq!(parsed.manifest.pak, 1);
    assert_eq!(parsed.manifest.name, Some(name("@shawn/libnes")));
    assert_eq!(parsed.warnings.len(), 1);
    assert_eq!(parsed.warnings[0].field(), "flavor");
}

#[test]
fn parse_error_names_the_field_path() {
    let error = parse(r#"{ "pak": 1, "dependencies": { "libnes": { "pak": "@shawn/libnes@0.2", "profile": 3 } } }"#)
        .expect_err("profile is not a string");
    assert_eq!(error.problems()[0].field(), "dependencies.libnes.profile");
    assert_eq!(
        error.to_string(),
        "\"profile\" in dependency \"libnes\" should be text in quotes"
    );
}

#[test]
fn parse_reports_every_problem_not_the_first() {
    let found = problems(r#"{ "pak": 1, "name": "libnes", "version": "1", "tags": ["NES"] }"#);
    let fields: Vec<&str> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["name", "version", "tags.0"]);
    assert_eq!(
        found[0].1,
        ProblemKind::Name(NameError::NoScope, "libnes".to_owned())
    );
    assert!(matches!(found[1].1, ProblemKind::Version(_)));
    assert_eq!(found[2].1, ProblemKind::NotLowercase);
}

#[test]
fn parse_rejects_text_that_is_not_a_json_object() {
    assert!(matches!(
        problems("{ \"pak\": 1,")[0],
        (ref field, ProblemKind::Shape(Shape::Syntax { .. })) if field.is_empty()
    ));
    assert_eq!(
        problems("[1]"),
        problem(
            "",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an object"
            })
        )
    );
    assert!(matches!(
        problems("")[0].1,
        ProblemKind::Shape(Shape::Syntax { .. })
    ));
}

#[test]
fn parse_refuses_a_key_given_twice() {
    assert_eq!(
        problems(r#"{ "pak": 1, "dependencies": { "@shawn/a": "1", "@shawn/a": "2" } }"#),
        problem(
            "",
            ProblemKind::Shape(Shape::Syntax {
                line: 1,
                twice: Some("@shawn/a".to_owned())
            })
        )
    );
}

#[test]
fn parse_survives_deep_nesting() {
    let text = format!(
        r#"{{ "pak": 1, "x": {}{} }}"#,
        "[".repeat(10_000),
        "]".repeat(10_000)
    );
    assert!(matches!(
        problems(&text)[0].1,
        ProblemKind::Shape(Shape::Syntax { .. })
    ));
}

#[test]
fn consumer_only_manifest_parses_without_identity() {
    let parsed = read(r#"{ "pak": 1, "dependencies": { "@acme/sfx-pack": "1.0" } }"#);
    let manifest = parsed.manifest;
    assert_eq!(manifest.name, None);
    assert_eq!(manifest.version, None);
    assert_eq!(manifest.description, None);
    assert_eq!(manifest.license, None);
    assert_eq!(manifest.files, None);
    assert_eq!(
        manifest.dependencies,
        vec![Dependency {
            key: "@acme/sfx-pack".to_owned(),
            source: Source::Registry {
                name: name("@acme/sfx-pack"),
                requirement: requirement("1.0"),
            },
            profile: None,
        }]
    );
    assert_eq!(parsed.warnings.len(), 0);
    assert!(parse(r#"{ "pak": 1 }"#).is_ok());
}

#[test]
fn pak_missing_is_an_error() {
    assert_eq!(
        problems(r#"{ "name": "@shawn/libnes" }"#),
        problem("pak", ProblemKind::Shape(Shape::Missing))
    );
}

#[test]
fn pak_not_an_integer_is_an_error() {
    for value in [r#""1""#, "1.0", "1.5", "true", "null", "[1]"] {
        assert_eq!(
            problems(&format!(r#"{{ "pak": {value} }}"#)),
            problem(
                "pak",
                ProblemKind::Shape(Shape::WrongType {
                    expected: "an integer"
                })
            ),
            "{value}"
        );
    }
}

#[test]
fn pak_other_than_one_is_an_error() {
    for value in ["0", "2", "-1", "18446744073709551615"] {
        assert_eq!(
            problems(&format!(r#"{{ "pak": {value}, "unknown": 1 }}"#)),
            problem("pak", ProblemKind::UnsupportedFormat),
            "{value}"
        );
    }
}

#[test]
fn name_is_checked() {
    assert_eq!(
        read(r#"{ "pak": 1, "name": "@shawn/lib-nes2" }"#)
            .manifest
            .name,
        Some(name("@shawn/lib-nes2"))
    );
    let long = "a".repeat(65);
    let cases = [
        ("shawn/libnes".to_owned(), NameError::NoScope),
        ("@shawn".to_owned(), NameError::NoSlash),
        ("@Shawn/libnes".to_owned(), NameError::Character('S')),
        ("@shawn/lib.nes".to_owned(), NameError::Character('.')),
        (format!("@{long}/libnes"), NameError::TooLong),
        (format!("@shawn/{long}"), NameError::TooLong),
        ("@shawn/-libnes".to_owned(), NameError::EdgeHyphen),
        ("@shawn-/libnes".to_owned(), NameError::EdgeHyphen),
        ("@shawn/lib--nes".to_owned(), NameError::DoubleHyphen),
    ];
    for (text, error) in cases {
        assert_eq!(
            problems(&format!(r#"{{ "pak": 1, "name": "{text}" }}"#)),
            problem("name", ProblemKind::Name(error, text.clone())),
            "{text}"
        );
    }
    assert_eq!(
        problems(r#"{ "pak": 1, "name": 7 }"#),
        problem(
            "name",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string"
            })
        )
    );
}

#[test]
fn version_is_checked_as_semver() {
    let parsed = read(r#"{ "pak": 1, "version": "1.2.3-beta.1+build.5" }"#);
    assert_eq!(
        parsed.manifest.version,
        Some(semver::Version::parse("1.2.3-beta.1+build.5").expect("valid"))
    );
    for text in ["1.2", "v1.2.3", "01.2.3", "1.2.3.4", ""] {
        let found = problems(&format!(r#"{{ "pak": 1, "version": "{text}" }}"#));
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].0, "version");
        assert!(matches!(found[0].1, ProblemKind::Version(_)), "{text}");
    }
}

#[test]
fn description_is_one_line_of_at_most_200_characters() {
    let longest = "é".repeat(200);
    let parsed = read(&format!(r#"{{ "pak": 1, "description": "{longest}" }}"#));
    assert_eq!(parsed.manifest.description, Some(longest));
    assert_eq!(
        problems(&format!(
            r#"{{ "pak": 1, "description": "{}" }}"#,
            "a".repeat(201)
        )),
        problem("description", ProblemKind::TooLong)
    );
    for text in [r"one\ntwo", r"one\rtwo"] {
        assert_eq!(
            problems(&format!(r#"{{ "pak": 1, "description": "{text}" }}"#)),
            problem("description", ProblemKind::NotOneLine)
        );
    }
}

#[test]
fn license_accepts_well_formed_expressions_with_unknown_ids() {
    for text in [
        "MIT",
        "MIT OR Apache-2.0",
        "(MIT AND CC-BY-4.0) OR GPL-2.0-only WITH Classpath-exception-2.0",
        "LicenseRef-Commercial",
        "TODO",
    ] {
        let parsed = read(&format!(r#"{{ "pak": 1, "license": "{text}" }}"#));
        assert_eq!(
            parsed.manifest.license.map(|license| license.to_string()),
            Some(text.to_owned())
        );
    }
}

#[test]
fn license_rejects_malformed_expressions() {
    for text in [
        "",
        "MIT AND",
        "MIT OR (Apache-2.0",
        "MIT Apache-2.0",
        "AND MIT",
    ] {
        let found = problems(&format!(r#"{{ "pak": 1, "license": "{text}" }}"#));
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].0, "license");
        assert!(matches!(found[0].1, ProblemKind::License(_)), "{text}");
    }
}

#[test]
fn files_entries_parse_as_strings_objects_and_alternatives() {
    let parsed = read(
        r#"{ "pak": 1, "files": [
            "inc",
            { "path": "headers/", "kind": "include" },
            { "path": "build/out/fx.lib", "to": "lib/fx.lib" },
            [
                { "path": "build/lib/libnes.ilib", "for": "retro65@0.9" },
                "build/lib/libnes.lib"
            ]
        ] }"#,
    );
    assert_eq!(
        parsed.manifest.files,
        Some(vec![
            Entry::File(file("inc")),
            Entry::File(File {
                path: path("headers/"),
                kind: Some("include".to_owned()),
                to: None,
            }),
            Entry::File(File {
                path: path("build/out/fx.lib"),
                kind: None,
                to: Some(path("lib/fx.lib")),
            }),
            Entry::Alternatives(vec![
                Alternative {
                    file: file("build/lib/libnes.ilib"),
                    target: Some(Compatibility {
                        name: "retro65".to_owned(),
                        version: Some("0.9".to_owned()),
                    }),
                },
                Alternative {
                    file: file("build/lib/libnes.lib"),
                    target: None,
                },
            ]),
        ])
    );
    assert_eq!(parsed.warnings.len(), 0);
}

#[test]
fn files_entries_with_bad_shapes_are_errors() {
    assert_eq!(
        problems(r#"{ "pak": 1, "files": "include" }"#),
        problem(
            "files",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an array"
            })
        )
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "files": [3] }"#),
        problem(
            "files.0",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a path or an object"
            })
        )
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "files": [{ "kind": "include" }] }"#),
        problem("files.0.path", ProblemKind::Shape(Shape::Missing))
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "files": [[]] }"#),
        problem("files.0", ProblemKind::Shape(Shape::Empty))
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "files": [["a.lib", ["b.lib"]]] }"#),
        problem("files.0.1", ProblemKind::NestedList)
    );
}

#[test]
fn for_outside_a_sub_list_is_an_unknown_field() {
    let parsed = read(r#"{ "pak": 1, "files": [{ "path": "a.lib", "for": "cc65" }] }"#);
    assert_eq!(parsed.warnings[0].field(), "files.0.for");
}

#[test]
fn profiles_parse_as_named_lists() {
    let parsed = read(
        r#"{ "pak": 1, "profiles": {
            "nrom": ["build/lib/libnes-nrom.lib", "cfg/libnes-nrom.cfg"],
            "unrom": [["build/lib/libnes-unrom.ilib", "build/lib/libnes-unrom.lib"]]
        } }"#,
    );
    let expected = vec![
        (
            "nrom".to_owned(),
            vec![
                Entry::File(file("build/lib/libnes-nrom.lib")),
                Entry::File(file("cfg/libnes-nrom.cfg")),
            ],
        ),
        (
            "unrom".to_owned(),
            vec![Entry::Alternatives(vec![
                Alternative {
                    file: file("build/lib/libnes-unrom.ilib"),
                    target: None,
                },
                Alternative {
                    file: file("build/lib/libnes-unrom.lib"),
                    target: None,
                },
            ])],
        ),
    ];
    assert_eq!(parsed.manifest.profiles, expected);
    assert_eq!(
        problems(r#"{ "pak": 1, "profiles": { "nrom": "a.lib" } }"#),
        problem(
            "profiles.nrom",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an array"
            })
        )
    );
}

#[test]
fn escaping_paths_in_files_profiles_and_main_are_errors() {
    let text = r#"{ "pak": 1,
        "files": ["lib\\fx.lib", "/etc/passwd", "../secret", { "path": "ok.lib", "to": "lib/../../x" }],
        "profiles": { "nrom": [["C:/lib", "a/../.."]] },
        "main": { "c": "..", "asm": "include\\snd.inc" }
    }"#;
    assert_eq!(
        problems(text),
        vec![
            path_problem("files.0", PathError::Backslash, "lib\\fx.lib"),
            path_problem("files.1", PathError::Absolute, "/etc/passwd"),
            path_problem("files.2", PathError::Parent, "../secret"),
            path_problem("files.3.to", PathError::Parent, "lib/../../x"),
            path_problem("profiles.nrom.0.0", PathError::Absolute, "C:/lib"),
            path_problem("profiles.nrom.0.1", PathError::Parent, "a/../.."),
            path_problem("main.c", PathError::Parent, ".."),
            path_problem("main.asm", PathError::Backslash, "include\\snd.inc"),
        ]
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "main": "/include/engine.h" }"#),
        vec![path_problem(
            "main",
            PathError::Absolute,
            "/include/engine.h"
        )]
    );
}

#[test]
fn main_parses_as_a_string_or_a_map_of_strings() {
    assert_eq!(
        read(r#"{ "pak": 1, "main": "include/engine.h" }"#)
            .manifest
            .main,
        Some(Main::Path(path("include/engine.h")))
    );
    let parsed =
        read(r#"{ "pak": 1, "main": { "c": "include/snd.h", "asm": "include/snd.inc" } }"#);
    let mut expected = BTreeMap::new();
    expected.insert("c".to_owned(), path("include/snd.h"));
    expected.insert("asm".to_owned(), path("include/snd.inc"));
    assert_eq!(parsed.manifest.main, Some(Main::Map(expected)));
    assert_eq!(
        problems(r#"{ "pak": 1, "main": ["a.h"] }"#),
        problem(
            "main",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string or an object"
            })
        )
    );
    assert_eq!(
        problems(r#"{ "pak": 1, "main": { "c": 1 } }"#),
        problem(
            "main.c",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string"
            })
        )
    );
}

#[test]
fn kinds_parse_as_kind_to_endings() {
    let parsed =
        read(r#"{ "pak": 1, "kinds": { "lib": [".ilib"], "include": [".pas", ".bas"] } }"#);
    let mut expected = BTreeMap::new();
    expected.insert("lib".to_owned(), vec![".ilib".to_owned()]);
    expected.insert(
        "include".to_owned(),
        vec![".pas".to_owned(), ".bas".to_owned()],
    );
    assert_eq!(parsed.manifest.kinds, expected);
}

#[test]
fn an_ending_under_two_kinds_is_an_error() {
    assert_eq!(
        problems(r#"{ "pak": 1, "kinds": { "include": [".pas"], "tutorial": [".md", ".pas"] } }"#),
        problem(
            "kinds.tutorial.1",
            ProblemKind::EndingUnderTwoKinds {
                ending: ".pas".to_owned(),
                first: "include".to_owned(),
            }
        )
    );
}

#[test]
fn dependencies_parse_each_form() {
    let parsed = read(
        r#"{ "pak": 1, "dependencies": {
            "@shawn/libgfx": "0.1.0",
            "libnes@0.2": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },
            "libnes-git": { "pak": "github:manybyte/libnes#a1b2c3", "profile": "unrom" },
            "libnes-tags": { "pak": "github:manybyte/libnes@1.2" },
            "libnes-main": { "pak": "github:manybyte/libnes" },
            "libnes-local": { "pak": "file:../libnes/libnes.pak", "profile": "unrom" },
            "@shawn/engine": {
                "version": "0.1",
                "path": "../engine",
                "git": "https://github.com/shawn/engine",
                "rev": "v0.1.0"
            }
        } }"#,
    );
    let github = |pin| Source::Github {
        repo: GithubRepo::parse("manybyte/libnes").expect("valid"),
        pin,
    };
    let dependency = |key: &str, source, profile: Option<&str>| Dependency {
        key: key.to_owned(),
        source,
        profile: profile.map(str::to_owned),
    };
    assert_eq!(
        parsed.manifest.dependencies,
        vec![
            dependency(
                "@shawn/libgfx",
                Source::Registry {
                    name: name("@shawn/libgfx"),
                    requirement: requirement("0.1.0"),
                },
                None
            ),
            dependency(
                "libnes@0.2",
                Source::Registry {
                    name: name("@shawn/libnes"),
                    requirement: requirement("0.2"),
                },
                Some("unrom")
            ),
            dependency(
                "libnes-git",
                github(Some(GitPin::Rev("a1b2c3".to_owned()))),
                Some("unrom")
            ),
            dependency(
                "libnes-tags",
                github(Some(GitPin::Requirement(requirement("1.2")))),
                None
            ),
            dependency("libnes-main", github(None), None),
            dependency(
                "libnes-local",
                Source::File {
                    path: DependencyPath::parse("../libnes/libnes.pak").expect("valid"),
                },
                Some("unrom")
            ),
            dependency(
                "@shawn/engine",
                Source::Path {
                    name: name("@shawn/engine"),
                    path: DependencyPath::parse("../engine").expect("valid"),
                    version: Some(requirement("0.1")),
                    git: Some("https://github.com/shawn/engine".to_owned()),
                    rev: Some("v0.1.0".to_owned()),
                },
                None
            ),
        ]
    );
}

#[test]
fn version_git_or_rev_without_path_is_an_error() {
    assert_eq!(
        problems(
            r#"{ "pak": 1, "dependencies": {
                "libnes": { "pak": "@shawn/libnes@0.2", "version": "0.2", "git": "https://x", "rev": "v1" }
            } }"#
        ),
        vec![
            (
                "dependencies.libnes.version".to_owned(),
                ProblemKind::NeedsPath
            ),
            ("dependencies.libnes.git".to_owned(), ProblemKind::NeedsPath),
            ("dependencies.libnes.rev".to_owned(), ProblemKind::NeedsPath),
        ]
    );
}

#[test]
fn dependency_entries_with_bad_values_are_errors() {
    let cases = [
        (
            r#""@shawn/libnes": "^x""#,
            "dependencies.@shawn/libnes",
            "requirement",
        ),
        (r#""libnes": "0.2""#, "dependencies.libnes", "name"),
        (r#""libnes": 2"#, "dependencies.libnes", "type"),
        (
            r#""libnes": { "pak": "@shawn/libnes" }"#,
            "dependencies.libnes.pak",
            "missing requirement",
        ),
        (
            r#""libnes": { "pak": "github:libnes" }"#,
            "dependencies.libnes.pak",
            "github",
        ),
        (
            r#""libnes": { "pak": "github:a/b@1#c" }"#,
            "dependencies.libnes.pak",
            "both",
        ),
        (
            r#""libnes": { "profile": "unrom" }"#,
            "dependencies.libnes",
            "no source",
        ),
        (
            r#""@shawn/libnes": { "pak": "@shawn/libnes@1", "path": "../libnes" }"#,
            "dependencies.@shawn/libnes",
            "two sources",
        ),
        (
            r#""engine": { "path": "../engine" }"#,
            "dependencies.engine",
            "path key name",
        ),
        (
            r#""@shawn/engine": { "path": "C:/engine" }"#,
            "dependencies.@shawn/engine.path",
            "path",
        ),
        (
            r#""libnes": { "pak": "file:/libnes.pak" }"#,
            "dependencies.libnes.pak",
            "path",
        ),
    ];
    for (entry, field, case) in cases {
        let found = problems(&format!(r#"{{ "pak": 1, "dependencies": {{ {entry} }} }}"#));
        assert_eq!(found.len(), 1, "{case}: {found:?}");
        assert_eq!(found[0].0, field, "{case}");
        let matched = match case {
            "requirement" => matches!(found[0].1, ProblemKind::Requirement(_)),
            "name" | "path key name" => matches!(found[0].1, ProblemKind::Name(..)),
            "type" => matches!(found[0].1, ProblemKind::Shape(Shape::WrongType { .. })),
            "missing requirement" => found[0].1 == ProblemKind::MissingRequirement,
            "github" => found[0].1 == ProblemKind::GithubRepo,
            "both" => found[0].1 == ProblemKind::RequirementAndRev,
            "no source" => found[0].1 == ProblemKind::NeedsSource,
            "two sources" => found[0].1 == ProblemKind::TwoSources,
            "path" => matches!(found[0].1, ProblemKind::Path(PathError::Absolute, _)),
            _ => false,
        };
        assert!(matched, "{case}: {found:?}");
    }
}

#[test]
fn other_fields_parse_with_their_stated_types() {
    let parsed = read(
        r#"{
            "pak": 1,
            "tags": ["lib", "nes", "6502"],
            "exclude": ["include/**/*.bak"],
            "compatibility": ["nes", ["anrom", "axrom"], ["retro65", "cc65@2.19"]],
            "peerDependencies": { "@shawn/libsnd": "0.2" },
            "dependencies": { "libnes@0.2": { "pak": "@shawn/libnes@0.2" } },
            "use": ["libnes@0.2"],
            "glossary": { "axrom": ["anrom"] },
            "allowConflicts": ["@shawn/libnes"],
            "overrides": { "@acme/sfx-pack": { "path": "patches/sfx-pack" } },
            "scripts": { "prepack": "make all" },
            "authors": ["Shawn"],
            "repository": { "type": "git", "url": "https://github.com/shawn/libnes" },
            "homepage": "https://example.com",
            "readme": "README.md"
        }"#,
    );
    let manifest = parsed.manifest;
    let entry = |name: &str, version: Option<&str>| Compatibility {
        name: name.to_owned(),
        version: version.map(str::to_owned),
    };
    assert_eq!(manifest.tags, ["lib", "nes", "6502"]);
    assert_eq!(manifest.exclude, ["include/**/*.bak"]);
    assert_eq!(
        manifest.compatibility,
        vec![
            vec![entry("nes", None)],
            vec![entry("anrom", None), entry("axrom", None)],
            vec![entry("retro65", None), entry("cc65", Some("2.19"))],
        ]
    );
    assert_eq!(manifest.peer_dependencies[0].key, "@shawn/libsnd");
    assert_eq!(manifest.uses, ["libnes@0.2"]);
    assert_eq!(manifest.glossary["axrom"], ["anrom"]);
    assert_eq!(manifest.allow_conflicts, [name("@shawn/libnes")]);
    assert_eq!(
        manifest.overrides[0].source,
        Source::Path {
            name: name("@acme/sfx-pack"),
            path: DependencyPath::parse("patches/sfx-pack").expect("valid"),
            version: None,
            git: None,
            rev: None,
        }
    );
    assert_eq!(manifest.scripts.prepack.as_deref(), Some("make all"));
    assert_eq!(manifest.authors, Some(serde_json::json!(["Shawn"])));
    assert_eq!(
        manifest.repository,
        Some(serde_json::json!({ "type": "git", "url": "https://github.com/shawn/libnes" }))
    );
    assert_eq!(manifest.homepage.as_deref(), Some("https://example.com"));
    assert_eq!(manifest.readme.as_deref(), Some("README.md"));
    assert_eq!(parsed.warnings.len(), 0);
}

#[test]
fn other_fields_with_the_wrong_type_or_value_are_errors() {
    let cases = [
        (
            r#""tags": "nes""#,
            "tags",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an array",
            }),
        ),
        (r#""tags": ["NES"]"#, "tags.0", ProblemKind::NotLowercase),
        (
            r#""exclude": [1]"#,
            "exclude.0",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string",
            }),
        ),
        (
            r#""compatibility": [[]]"#,
            "compatibility.0",
            ProblemKind::Shape(Shape::Empty),
        ),
        (
            r#""compatibility": [[["nes"]]]"#,
            "compatibility.0.0",
            ProblemKind::NestedList,
        ),
        (
            r#""compatibility": ["cc65@2.x"]"#,
            "compatibility.0",
            ProblemKind::CompatibilityVersion,
        ),
        (
            r#""compatibility": ["@2.19"]"#,
            "compatibility.0",
            ProblemKind::Shape(Shape::Empty),
        ),
        (
            r#""peerDependencies": []"#,
            "peerDependencies",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an object",
            }),
        ),
        (
            r#""use": ["libnes@0.3"]"#,
            "use.0",
            ProblemKind::UnknownDependency,
        ),
        (
            r#""glossary": { "lib": "libs" }"#,
            "glossary.lib",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an array",
            }),
        ),
        (
            r#""allowConflicts": ["libnes"]"#,
            "allowConflicts.0",
            ProblemKind::Name(NameError::NoScope, "libnes".to_owned()),
        ),
        (
            r#""scripts": { "prepack": 1 }"#,
            "scripts.prepack",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string",
            }),
        ),
        (
            r#""homepage": 1"#,
            "homepage",
            ProblemKind::Shape(Shape::WrongType {
                expected: "a string",
            }),
        ),
    ];
    for (entry, field, kind) in cases {
        assert_eq!(
            problems(&format!(r#"{{ "pak": 1, {entry} }}"#)),
            problem(field, kind),
            "{entry}"
        );
    }
}

#[test]
fn each_unknown_field_warns_by_name() {
    let parsed = read(
        r#"{
            "pak": 1,
            "nmae": "@shawn/libnes",
            "files": [{ "path": "a.lib", "knd": "lib" }],
            "dependencies": { "libnes": { "pak": "@shawn/libnes@0.2", "flavor": "x" } },
            "scripts": { "postinstall": "rm -rf /" },
            "postinstall": "x"
        }"#,
    );
    let fields: Vec<&str> = parsed
        .warnings
        .iter()
        .map(crate::manifest::Warning::field)
        .collect();
    assert_eq!(
        fields,
        [
            "nmae",
            "files.0.knd",
            "dependencies.libnes.flavor",
            "scripts.postinstall",
            "postinstall"
        ]
    );
    assert!(
        parsed
            .warnings
            .iter()
            .all(|w| w.kind() == WarningKind::UnknownField)
    );
    assert_eq!(
        parsed.warnings[0].to_string(),
        "pak doesn't know \"nmae\"; check its spelling"
    );
}

#[test]
fn spec_examples_parse() {
    let libnes = read(
        r#"{
          "pak": 1,
          "name": "@shawn/libnes",
          "version": "0.2.0",
          "description": "NES runtime for ca65 and cc65: startup, NMI and IRQ hooks, PPU, APU, OAM, pads, palettes and VRAM buffering",
          "license": "MIT",
          "compatibility": ["nes", ["retro65", "cc65@2.19"]],
          "tags": ["retro65", "ca65", "cc65", "lib", "nes", "6502", "nrom", "unrom", "mmc1", "mmc3", "axrom", "m30"],
          "scripts": { "prepack": "make all" },
          "files": ["inc", "include", "README.md", "LICENSE"],
          "profiles": {
            "nrom":  ["build/lib/libnes-nrom.lib", "cfg/libnes-nrom.cfg"],
            "unrom": ["build/lib/libnes-unrom.lib", "cfg/libnes-unrom.cfg"],
            "mmc1":  ["build/lib/libnes-mmc1.lib"],
            "mmc3":  ["build/lib/libnes-mmc3.lib"],
            "axrom": ["build/lib/libnes-axrom.lib"],
            "m30":   ["build/lib/libnes-m30.lib"]
          }
        }"#,
    );
    assert_eq!(libnes.warnings.len(), 0);
    assert_eq!(libnes.manifest.profiles.len(), 6);

    let project = read(
        r#"{
          "pak": 1,
          "compatibility": ["nes", "retro65@0.9", "unrom"],
          "dependencies": {
            "@shawn/libnes": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },
            "@acme/sfx-pack": "1.0"
          }
        }"#,
    );
    assert_eq!(project.warnings.len(), 0);
    assert_eq!(project.manifest.dependencies.len(), 2);
}

#[test]
fn overrides_require_the_package_name_and_forbid_a_profile() {
    for (text, expected) in [
        (
            r#"{"pak":1,"overrides":{"alias":{"pak":"file:fix.pak"}}}"#,
            "overrides.alias",
        ),
        (
            r#"{"pak":1,"overrides":{"@acme/fx":{"pak":"@acme/other@1"}}}"#,
            "overrides.@acme/fx.pak",
        ),
        (
            r#"{"pak":1,"overrides":{"@acme/fx":{"path":"fix","profile":"board"}}}"#,
            "overrides.@acme/fx.profile",
        ),
    ] {
        let error = parse(text).expect_err(text);
        let fields: Vec<_> = error
            .problems()
            .iter()
            .map(crate::fields::FieldProblem::field)
            .collect();
        assert_eq!(fields, [expected]);
    }
}
