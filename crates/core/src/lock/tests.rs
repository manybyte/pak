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

use super::{Lock, Locked, NonEmpty, PackageVersion, ProblemKind, parse};
use crate::fields::Shape;
use crate::manifest::{DependencyPath, GithubRepo};
use crate::manifest::{NameError, PathError};
use crate::pack::Cksum;

const A: &str = "sha256:e7b15eb4de578cb26ec0770742453e3a0ebebc755b6007db1da991c0cd9bbd54";
const B: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
const C: &str = "sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";

/// The spec's example, spec → Lockfile, with real checksums.
fn spec_example() -> String {
    format!(
        r#"{{
  "lockVersion": 1,
  "packages": {{
    "@shawn/engine@0.1.0": {{ "source": "path:../engine", "git": "https://github.com/shawn/engine", "rev": "3f9a2c1" }},
    "@shawn/libnes@0.1.4": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/libnes@0.2.0": {{ "source": "registry", "cksum": "{B}" }},
    "@acme/sfx-pack@1.0.0": {{ "source": "registry", "cksum": "{C}" }}
  }},
  "aliases": {{
    "libnes@0.1": "@shawn/libnes@0.1.4",
    "libnes@0.2": "@shawn/libnes@0.2.0"
  }}
}}
"#
    )
}

fn id(text: &str) -> PackageVersion {
    PackageVersion::parse(text).expect("test id is valid")
}

fn cksum(text: &str) -> Cksum {
    Cksum::parse(text).expect("test checksum is valid")
}

fn said(text: &str) -> NonEmpty {
    NonEmpty::new(text).expect("test text says something")
}

fn registry(sum: &str) -> Locked {
    Locked::Registry {
        cksum: cksum(sum),
        installed: None,
    }
}

fn problems(text: &str) -> Vec<(String, ProblemKind)> {
    parse(text)
        .expect_err("the lockfile is broken")
        .problems()
        .iter()
        .map(|problem| (problem.field().to_owned(), problem.kind().clone()))
        .collect()
}

fn problem(field: &str, kind: ProblemKind) -> (String, ProblemKind) {
    (field.to_owned(), kind)
}

#[test]
fn spec_example_reads_into_its_packages_and_aliases() {
    let lock = parse(&spec_example()).expect("the spec's example reads");

    let mut expected = Lock::default();
    expected.insert(
        id("@shawn/engine@0.1.0"),
        Locked::Path {
            path: DependencyPath::parse("../engine").expect("valid"),
            cksum: None,
            installed: None,
            git: Some(said("https://github.com/shawn/engine")),
            rev: Some(said("3f9a2c1")),
        },
    );
    expected.insert(id("@shawn/libnes@0.1.4"), registry(A));
    expected.insert(id("@shawn/libnes@0.2.0"), registry(B));
    expected.insert(id("@acme/sfx-pack@1.0.0"), registry(C));
    for (alias, target) in [
        ("libnes@0.1", "@shawn/libnes@0.1.4"),
        ("libnes@0.2", "@shawn/libnes@0.2.0"),
    ] {
        expected
            .alias(said(alias), id(target))
            .expect("the target is locked");
    }
    assert_eq!(lock, expected);
}

#[test]
fn text_that_is_not_a_lockfile_is_refused() {
    assert_eq!(
        problems("{"),
        [problem(
            "",
            ProblemKind::Shape(Shape::Syntax {
                line: 1,
                twice: None
            })
        )]
    );
    assert_eq!(
        problems("[]"),
        [problem(
            "",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an object"
            })
        )]
    );
    assert_eq!(
        problems(r#"{"packages": {}}"#),
        [problem("lockVersion", ProblemKind::Shape(Shape::Missing))]
    );
    assert_eq!(
        problems(r#"{"lockVersion": 2, "packages": {}}"#),
        [problem("lockVersion", ProblemKind::UnsupportedVersion)]
    );
    assert_eq!(
        problems(r#"{"lockVersion": "1", "packages": {}}"#),
        [problem(
            "lockVersion",
            ProblemKind::Shape(Shape::WrongType {
                expected: "an integer"
            })
        )]
    );
}

#[test]
fn every_problem_reads_as_a_damaged_lockfile_but_a_newer_version() {
    let shown = |text: &str| {
        parse(text)
            .expect_err("the lockfile is broken")
            .problems()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(shown("{"), ["pak.lock is damaged"]);
    assert_eq!(
        shown(r#"{"lockVersion": 2, "packages": {}}"#),
        ["pak.lock needs a newer pak"]
    );
}

#[test]
fn a_lockfile_with_several_problems_says_it_is_damaged_once() {
    let error = parse(r#"{"lockVersion": 1, "packages": {"a": {}, "b": {}}, "extra": true}"#)
        .expect_err("the lockfile is broken");
    assert!(error.problems().len() > 1, "{:?}", error.problems());
    assert_eq!(error.to_string(), "pak.lock is damaged");
}

#[test]
fn broken_lockfile_names_every_problem_and_where_it_is() {
    let text = format!(
        r#"{{
  "lockVersion": 1,
  "packages": {{
    "libnes@0.1.0": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/libnes": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/libnes@1.2": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/a@1.0.0": {{ "source": "npm", "cksum": "{A}" }},
    "@shawn/b@1.0.0": {{ "source": "registry", "cksum": "sha256:ABC", "installed": "sha256:ABC" }},
    "@shawn/c@1.0.0": {{ "source": "registry" }},
    "@shawn/d@1.0.0": {{ "source": "github:shawn/d", "rev": "a1b2c3" }},
    "@shawn/e@1.0.0": {{ "source": "file:../e.pak" }},
    "@shawn/f@1.0.0": {{ "source": "registry", "cksum": "{A}", "git": "https://x" }},
    "@shawn/g@1.0.0": {{ "source": "file:../g.pak", "cksum": "{A}", "rev": "a1b2c3" }},
    "@shawn/h@1.0.0": {{ "source": "registry", "cksum": "{A}", "flavor": "x" }},
    "@shawn/i@1.0.0": {{ "source": "path:/abs" }},
    "@shawn/j@1.0.0": {{ "source": "github:shawn/j", "cksum": "{A}" }},
    "@shawn/k@1.0.0": {{ "source": "github:shawn/k#main", "cksum": "{A}", "rev": "a1b2c3" }}
  }},
  "aliases": {{
    "libnes": "@shawn/libnes@9.9.9"
  }},
  "extra": true
}}"#
    );

    assert_eq!(
        problems(&text),
        [
            problem(
                "packages.libnes@0.1.0",
                ProblemKind::Name(NameError::NoScope)
            ),
            problem("packages.@shawn/libnes", ProblemKind::NoVersion),
            problem(
                "packages.@shawn/libnes@1.2",
                ProblemKind::Version(
                    "unexpected end of input while parsing minor version number".to_owned()
                )
            ),
            problem("packages.@shawn/a@1.0.0.source", ProblemKind::Source),
            problem("packages.@shawn/b@1.0.0.cksum", ProblemKind::Cksum),
            problem("packages.@shawn/b@1.0.0.installed", ProblemKind::Cksum),
            problem(
                "packages.@shawn/c@1.0.0.cksum",
                ProblemKind::Shape(Shape::Missing)
            ),
            problem(
                "packages.@shawn/d@1.0.0.cksum",
                ProblemKind::Shape(Shape::Missing)
            ),
            problem(
                "packages.@shawn/e@1.0.0.cksum",
                ProblemKind::Shape(Shape::Missing)
            ),
            problem("packages.@shawn/f@1.0.0.git", ProblemKind::GitNeedsPath),
            problem("packages.@shawn/g@1.0.0.rev", ProblemKind::RevNeedsGit),
            problem(
                "packages.@shawn/i@1.0.0.source",
                ProblemKind::Path(PathError::Absolute)
            ),
            problem(
                "packages.@shawn/j@1.0.0.rev",
                ProblemKind::Shape(Shape::Missing)
            ),
            problem("packages.@shawn/k@1.0.0.source", ProblemKind::Source),
            problem("aliases.libnes", ProblemKind::UnknownPackage),
            problem("packages.@shawn/h@1.0.0.flavor", ProblemKind::UnknownField),
            problem("extra", ProblemKind::UnknownField),
        ]
    );
}

#[test]
fn a_package_given_twice_is_refused_with_its_line() {
    let text = format!(
        r#"{{
  "lockVersion": 1,
  "packages": {{
    "@shawn/libnes@0.2.0": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/libnes@0.2.0": {{ "source": "registry", "cksum": "{B}" }}
  }}
}}"#
    );

    assert_eq!(
        problems(&text),
        [problem(
            "",
            ProblemKind::Shape(Shape::Syntax {
                line: 5,
                twice: Some("@shawn/libnes@0.2.0".to_owned())
            })
        )]
    );
}

#[test]
fn written_text_is_the_same_for_the_same_contents_and_reads_back() {
    let mut lock = parse(&spec_example()).expect("the spec's example reads");
    lock.insert(
        id("@manybyte/libnes@0.3.0"),
        Locked::Github {
            repo: GithubRepo::parse("manybyte/libnes").expect("valid"),
            cksum: cksum(A),
            installed: Some(cksum(B)),
            rev: said("a1b2c3d"),
        },
    );
    lock.insert(
        id("@manybyte/libgfx@0.1.0"),
        Locked::File {
            path: DependencyPath::parse("../libgfx/libgfx.pak").expect("valid"),
            cksum: cksum(B),
            installed: None,
        },
    );

    let expected = format!(
        r#"{{
  "lockVersion": 1,
  "packages": {{
    "@acme/sfx-pack@1.0.0": {{ "source": "registry", "cksum": "{C}" }},
    "@manybyte/libgfx@0.1.0": {{ "source": "file:../libgfx/libgfx.pak", "cksum": "{B}" }},
    "@manybyte/libnes@0.3.0": {{ "source": "github:manybyte/libnes", "cksum": "{A}", "installed": "{B}", "rev": "a1b2c3d" }},
    "@shawn/engine@0.1.0": {{ "source": "path:../engine", "git": "https://github.com/shawn/engine", "rev": "3f9a2c1" }},
    "@shawn/libnes@0.1.4": {{ "source": "registry", "cksum": "{A}" }},
    "@shawn/libnes@0.2.0": {{ "source": "registry", "cksum": "{B}" }}
  }},
  "aliases": {{
    "libnes@0.1": "@shawn/libnes@0.1.4",
    "libnes@0.2": "@shawn/libnes@0.2.0"
  }}
}}
"#
    );
    assert_eq!(lock.to_text(), expected);
    assert_eq!(parse(&lock.to_text()).expect("written text reads"), lock);
}

#[test]
fn written_text_of_an_empty_lock_reads_back() {
    let lock = Lock::default();

    assert_eq!(
        lock.to_text(),
        "{\n  \"lockVersion\": 1,\n  \"packages\": {},\n  \"aliases\": {}\n}\n"
    );
    assert_eq!(parse(&lock.to_text()).expect("written text reads"), lock);
}

#[test]
fn an_alias_to_a_package_not_locked_is_refused() {
    let mut lock = Lock::default();

    assert_eq!(
        lock.alias(said("libnes@0.2"), id("@shawn/libnes@0.2.0")),
        Err(ProblemKind::UnknownPackage)
    );
    assert!(lock.aliases().is_empty());
}

#[test]
fn problems_escape_characters_that_could_rewrite_the_terminal() {
    let text = "{\"lockVersion\": 1, \"packages\": {}, \"\\u001b[2J\\u202e\": 1}";

    assert_eq!(
        problems(text),
        [problem("\u{1b}[2J\u{202e}", ProblemKind::UnknownField)]
    );
    // The message quotes nothing from the file, so nothing in it can reach the terminal.
    let error = parse(text).expect_err("the lockfile is broken");
    assert_eq!(error.to_string(), "pak.lock is damaged");
}

#[test]
fn damaged_lockfiles_are_refused_never_a_panic() {
    let text = spec_example();
    for end in 0..text.len() - 1 {
        assert!(parse(&text[..end]).is_err(), "cut at {end} is refused");
    }
    for at in 0..text.len() {
        for stray in ['"', '{', '}', ':', ',', '@', '/', '0'] {
            let mut damaged = text.clone();
            damaged.replace_range(at..=at, &stray.to_string());
            // Either outcome is fine; reaching the next line shows it didn't panic.
            let _ = parse(&damaged);
        }
    }
}

#[test]
fn package_versions_sort_by_version_not_by_text() {
    assert!(id("@shawn/libnes@0.2.0") < id("@shawn/libnes@0.10.0"));
    assert_eq!(
        id("@shawn/libnes@0.10.0").to_string(),
        "@shawn/libnes@0.10.0"
    );
}

#[test]
fn a_path_record_stands_by_its_source_and_checksum_not_git_or_rev() {
    let path = DependencyPath::parse("../engine").expect("test path is valid");
    let lock = parse(&spec_example()).expect("the spec's example reads");
    let engine = id("@shawn/engine@0.1.0");
    let record = |sum: Option<&str>| Locked::Path {
        path: path.clone(),
        cksum: sum.map(cksum),
        installed: None,
        git: None,
        rev: None,
    };
    assert_eq!(
        lock.standing("@shawn/engine", &engine, &record(None)),
        super::Standing::Same
    );
    assert_eq!(
        lock.standing("@shawn/engine", &engine, &record(Some(A))),
        super::Standing::Changed { locked: engine }
    );
}
