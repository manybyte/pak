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

//! Checks the published schema against real manifests and independently chosen bad inputs.

use std::collections::BTreeSet;
use std::fs;
use std::iter::Peekable;
use std::path::Path;
use std::str::Chars;

use pak_core::fields::Shape;
use pak_core::manifest::{self, NameError, PathError, ProblemKind};
use serde_json::{Value, json};

#[test]
fn schema_accepts_story_and_example_manifests_and_rejects_invalid_shapes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let schema_path = root.join("schema/pak.schema.json");
    assert!(
        schema_path.is_file(),
        "version 1 needs schema/pak.schema.json"
    );
    let schema: Value = serde_json::from_slice(&fs::read(schema_path).unwrap()).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    audit(&schema);

    let mut count = 0;
    visit(&root.join("tests/stories"), &mut |path| {
        let text = fs::read_to_string(path).unwrap();
        if path.file_name().unwrap() == ".pak.json" {
            check_manifest(&schema, &text, &path.display().to_string());
            count += 1;
        } else if path.extension().is_some_and(|extension| extension == "md") {
            let mut blocks = text.split("```");
            while let Some(block) = blocks.next() {
                let _ = block;
                let Some(block) = blocks.next() else { break };
                let Some((header, body)) = block.split_once('\n') else {
                    continue;
                };
                let header = header.trim_end_matches('\r');
                if header.starts_with("json ") && header.ends_with(".pak.json") {
                    check_manifest(&schema, body, &format!("{}: {header}", path.display()));
                    count += 1;
                } else if header.starts_with("text given-zip ") {
                    for line in body.lines() {
                        if let Some(body) = line.strip_prefix(".pak.json => ") {
                            check_manifest(&schema, body, &path.display().to_string());
                            count += 1;
                        }
                    }
                }
            }
        }
    });
    assert!(
        count > 100,
        "story manifest discovery stopped working: {count}"
    );
    for (name, example) in [
        ("libnes", libnes_example()),
        ("audio-demo", audio_demo_example()),
    ] {
        check_manifest(&schema, &example.to_string(), name);
    }

    check_valid_shapes(&schema);
    check_invalid_shapes(&schema);
    println!(
        "validated {count} story manifests and 2 example manifests; positive and negative cases passed"
    );
}

// Each label names a reader branch, including the nested name, path and shape errors.
// Keep the match exhaustive so adding a reader error requires reviewing schema coverage.
fn rejection_rule(kind: &ProblemKind) -> &'static str {
    match kind {
        ProblemKind::Shape(Shape::Syntax { twice: None, .. }) => "syntax",
        ProblemKind::Shape(Shape::Syntax { twice: Some(_), .. }) => "duplicate key",
        ProblemKind::Shape(Shape::Missing) => "missing",
        ProblemKind::Shape(Shape::WrongType { .. }) => "type",
        ProblemKind::Shape(Shape::Empty) => "empty",
        ProblemKind::UnsupportedFormat => "format",
        ProblemKind::Name(error, _) => match error {
            NameError::NoScope => "name scope",
            NameError::NoSlash => "name slash",
            NameError::EmptyPart => "name empty part",
            NameError::Character(_) => "name character",
            NameError::TooLong => "name length",
            NameError::EdgeHyphen => "name edge hyphen",
            NameError::DoubleHyphen => "name double hyphen",
            NameError::Device => "name device",
        },
        ProblemKind::Path(error, _) => match error {
            PathError::Empty => "path empty",
            PathError::Backslash => "path backslash",
            PathError::Absolute => "path absolute",
            PathError::Parent => "path parent",
            PathError::Control => "path control",
            PathError::Untidy => "path untidy",
        },
        ProblemKind::Version(_) => "version",
        ProblemKind::Requirement(_) => "requirement",
        ProblemKind::License(_) => "license",
        ProblemKind::TooLong => "description length",
        ProblemKind::NotOneLine => "description line",
        ProblemKind::NotLowercase => "tag case",
        ProblemKind::NestedList => "nested list",
        ProblemKind::EndingUnderTwoKinds { .. } => "ending ownership",
        ProblemKind::CompatibilityVersion => "compatibility version",
        ProblemKind::MissingRequirement => "missing requirement",
        ProblemKind::GithubRepo => "github repository",
        ProblemKind::RequirementAndRev => "requirement and rev",
        ProblemKind::NeedsPath => "needs path",
        ProblemKind::NeedsSource => "needs source",
        ProblemKind::TwoSources => "two sources",
        ProblemKind::UnknownDependency => "unknown dependency",
        ProblemKind::OverrideProfile => "override profile",
        ProblemKind::OverrideName(_) => "override name",
    }
}

fn reader_rejects(text: &str, rule: &str) {
    let error = manifest::parse(text).expect_err(text);
    assert!(
        error
            .problems()
            .iter()
            .any(|problem| rejection_rule(problem.kind()) == rule),
        "expected {rule}: {error:?}; {text}"
    );
}

#[test]
fn schema_covers_reader_rejection_inventory() {
    let schema: Value = serde_json::from_str(include_str!("../schema/pak.schema.json")).unwrap();
    // These controls exercise rules the schema already enforced before the parity fixes.
    for (rule, value) in [
        (
            "name scope",
            json!({"pak":1,"overrides":{"alias":{"pak":"file:fix.pak"}}}),
        ),
        (
            "override profile",
            json!({"pak":1,"overrides":{"@a/b":{"path":"fix","profile":"board"}}}),
        ),
        ("missing", json!({})),
        ("type", json!(null)),
        ("empty", json!({"pak":1,"files":[[]]})),
        ("format", json!({"pak":2})),
        ("name scope", json!({"pak":1,"name":"a/b"})),
        ("name slash", json!({"pak":1,"name":"@ab"})),
        ("name empty part", json!({"pak":1,"name":"@/b"})),
        ("name character", json!({"pak":1,"name":"@A/b"})),
        (
            "name length",
            json!({"pak":1,"name":format!("@a/{}", "b".repeat(65))}),
        ),
        ("name edge hyphen", json!({"pak":1,"name":"@a/-b"})),
        ("name double hyphen", json!({"pak":1,"name":"@a/b--c"})),
        ("name device", json!({"pak":1,"name":"@a/con"})),
        ("path empty", json!({"pak":1,"files":[""]})),
        ("path backslash", json!({"pak":1,"files":["a\\b"]})),
        ("path absolute", json!({"pak":1,"files":["/a"]})),
        ("path parent", json!({"pak":1,"main":"../a"})),
        ("path control", json!({"pak":1,"files":["a\nb"]})),
        ("path untidy", json!({"pak":1,"files":["a//b"]})),
        ("version", json!({"pak":1,"version":"1.0"})),
        ("requirement", json!({"pak":1,"dependencies":{"@a/b":"^x"}})),
        ("license", json!({"pak":1,"license":""})),
        (
            "description length",
            json!({"pak":1,"description":"a".repeat(201)}),
        ),
        ("description line", json!({"pak":1,"description":"a\nb"})),
        ("tag case", json!({"pak":1,"tags":["NES"]})),
        ("nested list", json!({"pak":1,"files":[[["a"]]]})),
        (
            "compatibility version",
            json!({"pak":1,"compatibility":["cc65@2.x"]}),
        ),
        (
            "missing requirement",
            json!({"pak":1,"dependencies":{"alias":{"pak":"@a/b"}}}),
        ),
        (
            "github repository",
            json!({"pak":1,"dependencies":{"alias":{"pak":"github:a"}}}),
        ),
        (
            "requirement and rev",
            json!({"pak":1,"dependencies":{"alias":{"pak":"github:a/b@1#main"}}}),
        ),
        (
            "needs path",
            json!({"pak":1,"dependencies":{"alias":{"pak":"@a/b@1","version":"1"}}}),
        ),
        (
            "needs path",
            json!({"pak":1,"peerDependencies":{"alias":{"pak":"@a/b@1","git":"url"}}}),
        ),
        (
            "needs path",
            json!({"pak":1,"overrides":{"@a/b":{"pak":"@a/b@1","rev":"main"}}}),
        ),
        (
            "needs source",
            json!({"pak":1,"dependencies":{"alias":{"profile":"board"}}}),
        ),
        (
            "two sources",
            json!({"pak":1,"dependencies":{"@a/b":{"pak":"@a/b@1","path":"../b"}}}),
        ),
    ] {
        reader_rejects(&value.to_string(), rule);
        assert!(!valid(&schema, &schema, &value), "{rule}: {value}");
    }
}

#[test]
fn schema_rejects_new_reader_cases() {
    let schema: Value = serde_json::from_str(include_str!("../schema/pak.schema.json")).unwrap();
    let cases = new_reader_cases();
    let mut accepted = Vec::new();
    for (name, rule, value) in &cases {
        reader_rejects(&value.to_string(), rule);
        if valid(&schema, &schema, value) {
            println!("RED schema accepted {name}");
            accepted.push(name);
        } else {
            println!("GREEN schema rejected {name}");
        }
    }
    assert!(
        accepted.is_empty(),
        "schema accepted {} of {} reader rejections: {accepted:?}",
        accepted.len(),
        cases.len()
    );
    println!(
        "all {} new reader rejection cases rejected by schema",
        cases.len()
    );
}

fn new_reader_cases() -> Vec<(String, &'static str, Value)> {
    let mut cases = Vec::new();
    for (field, value) in [
        ("tags", json!([""])),
        ("exclude", json!([""])),
        ("use", json!([""])),
        ("glossary", json!({"lib":[""]})),
        ("scripts", json!({"prepack":""})),
        ("homepage", json!("")),
        ("readme", json!("")),
        ("files", json!([{"path":"a","kind":""}])),
        ("files", json!([[{"path":"a","kind":""}]])),
        ("profiles", json!({"board":[{"path":"a","kind":""}]})),
        (
            "dependencies",
            json!({"alias":{"pak":"@a/b@1","profile":""}}),
        ),
        ("peerDependencies", json!({"@a/b":{"path":"../b","git":""}})),
        ("overrides", json!({"@a/b":{"path":"../b","rev":""}})),
    ] {
        let mut document = json!({"pak":1});
        document[field] = value;
        cases.push((format!("nonempty {field}: {document}"), "empty", document));
    }
    for license in [
        " ",
        "MIT Apache-2.0",
        "MIT OR",
        "AND MIT",
        "MIT / Apache-2.0",
        "MIT +",
    ] {
        cases.push((
            format!("license {license:?}"),
            "license",
            json!({"pak":1,"license":license}),
        ));
    }
    for requirement in [
        "01.2.3", "1.02.3", "1.2.03", "1.*.3", "1.2-beta", "1.2+meta", "1.2.3-01", "*, >=1",
        ">1, *",
    ] {
        for field in ["dependencies", "peerDependencies", "overrides"] {
            let mut document = json!({"pak":1});
            document[field] = json!({"@a/b":requirement});
            cases.push((
                format!("{field} range {requirement}"),
                "requirement",
                document,
            ));
        }
        for (context, dependency) in [
            ("path", json!({"path":"../b","version":requirement})),
            (
                "registry source",
                json!({"pak":format!("@a/b@{requirement}")}),
            ),
            (
                "github source",
                json!({"pak":format!("github:a/b@{requirement}")}),
            ),
        ] {
            cases.push((
                format!("{context} range {requirement}"),
                "requirement",
                json!({"pak":1,"dependencies":{"@a/b":dependency}}),
            ));
        }
    }
    let excessive = vec![">=1"; 33].join(", ");
    cases.push((
        "33 comparators".to_owned(),
        "requirement",
        json!({"pak":1,"dependencies":{"@a/b":excessive}}),
    ));
    for value in [
        json!({"pak":1,"use":["missing"]}),
        json!({"pak":1,"dependencies":{},"use":["missing"]}),
    ] {
        cases.push((
            format!("use requires dependencies: {value}"),
            "unknown dependency",
            value,
        ));
    }
    cases
}

#[test]
fn schema_limitations_are_explicit_and_reader_checked() {
    let schema: Value = serde_json::from_str(include_str!("../schema/pak.schema.json")).unwrap();
    // JSON Schema validates values, not their JSON spelling, and has no dynamic key/value joins.
    // Patterns approximate the external parsers without limiting valid nesting or numeric syntax.
    let cannot_check = [
        (
            "syntax",
            "JSON syntax is checked before a schema receives a value",
            "{\"pak\":",
        ),
        (
            "duplicate key",
            "object values no longer retain duplicate keys",
            r#"{"pak":1,"future":{"x":1,"x":2}}"#,
        ),
        (
            "type",
            "JSON Schema treats 1.0 and 1e0 as integer 1; pak requires an integer token",
            r#"{"pak":1.0}"#,
        ),
        (
            "type",
            "JSON Schema treats 1e0 as integer 1 regardless of spelling",
            r#"{"pak":1e0}"#,
        ),
        (
            "version",
            "the SemVer pattern does not bound numeric components to Rust u64",
            r#"{"pak":1,"version":"18446744073709551616.0.0"}"#,
        ),
        (
            "requirement",
            "range patterns do not bound numeric components to Rust u64",
            r#"{"pak":1,"dependencies":{"@a/b":"18446744073709551616"}}"#,
        ),
        (
            "license",
            "a regular pattern cannot balance arbitrarily nested SPDX parentheses",
            r#"{"pak":1,"license":"(MIT"}"#,
        ),
        (
            "license",
            "SPDX token semantics such as GNU suffix/plus combinations need the SPDX parser",
            r#"{"pak":1,"license":"GPL-3.0-only+"}"#,
        ),
        (
            "ending ownership",
            "JSON Schema cannot compare endings across arbitrary kind properties",
            r#"{"pak":1,"kinds":{"one":[".x"],"two":[".x"]}}"#,
        ),
        (
            "unknown dependency",
            "JSON Schema cannot require use items to equal arbitrary dependency keys",
            r#"{"pak":1,"dependencies":{"@a/b":"1"},"use":["missing"]}"#,
        ),
    ];
    for (rule, reason, text) in cannot_check {
        assert!(!reason.is_empty());
        reader_rejects(text, rule);
        if let Ok(value) = serde_json::from_str::<Value>(text) {
            assert!(
                valid(&schema, &schema, &value),
                "limitation now enforceable: {rule}: {reason}"
            );
        }
        println!("schema cannot check {rule}: {reason}");
    }
}

fn libnes_example() -> Value {
    json!({
        "pak": 1,
        "name": "@manybyte/libnes",
        "version": "0.1.0",
        "description": "NES library for ca65 and cc65 programs built with retro65.",
        "tags": [
            "lib",
            "nes",
            "6502",
            "ca65",
            "cc65",
            "retro65"
        ],
        "files": [
            {
                "path": "asminc",
                "kind": "include"
            },
            "include"
        ],
        "profiles": {
            "nrom": [
                "lib/libnes-nrom.lib",
                "cfg/libnes-nrom.cfg"
            ],
            "unrom": [
                "lib/libnes-unrom.lib",
                "cfg/libnes-unrom.cfg"
            ],
            "unrom-256k": [
                "lib/libnes-unrom.lib",
                "cfg/libnes-unrom-256k.cfg"
            ],
            "unrom-nc": [
                "lib/libnes-unrom.lib",
                "cfg/libnes-unrom-nc.cfg"
            ],
            "mmc1": [
                "lib/libnes-mmc1.lib",
                "cfg/libnes-mmc1.cfg"
            ],
            "mmc1-512k": [
                "lib/libnes-mmc1.lib",
                "cfg/libnes-mmc1-512k.cfg"
            ],
            "mmc3": [
                "lib/libnes-mmc3.lib",
                "cfg/libnes-mmc3.cfg"
            ],
            "mmc3-512k": [
                "lib/libnes-mmc3.lib",
                "cfg/libnes-mmc3-512k.cfg"
            ],
            "axrom": [
                "lib/libnes-axrom.lib",
                "cfg/libnes-axrom.cfg"
            ],
            "m30": [
                "lib/libnes-m30.lib",
                "cfg/libnes-m30.cfg"
            ],
            "a53": [
                "lib/libnes-a53.lib",
                "cfg/libnes-a53.cfg"
            ]
        }
    })
}

fn audio_demo_example() -> Value {
    json!({
        "pak": 1,
        "name": "@manybyte/audio-demo",
        "version": "0.1.0",
        "description": "FamiStudio samples, songs and sound effects for NES audio demos.",
        "tags": [
            "assets",
            "nes",
            "audio",
            "famistudio"
        ],
        "kinds": {
            "sample": [
                ".dmc"
            ],
            "song": [
                ".track"
            ],
            "sfx": [
                ".sfx"
            ]
        },
        "files": [
            "audio/samples",
            "audio/songs",
            "audio/sfx"
        ],
        "exclude": [
            ".dirtype",
            "project.mbt",
            "*.sample",
            "*.wav"
        ]
    })
}

fn check_valid_shapes(schema: &Value) {
    for value in [
        json!({"pak":1}),
        json!({"pak":1,"future":{},"scripts":{"postinstall":false}}),
        json!({"pak":1,"authors":null,"repository":42}),
        json!({"pak":1,"files":[".","./","./inc/",{"path":"headers/","kind":"include","to":"inc"},[{"path":"a.lib","for":"cc65@2.19"},"b.lib"]],"profiles":{"board":[]}}),
        json!({"pak":1,"dependencies":{"@a/b":"^1.2, <2","alias":{"pak":"github:manybyte/libnes#main","profile":"unrom"},"@a/c":{"path":"../c","version":"0.1","git":"https://github.com/a/c","rev":"main"},"local":{"pak":"file:../x.pak"}},"use":["alias"]}),
        json!({"pak":1,"version":"1.0.0-beta.1+build.2","license":"(MIT OR Apache-2.0) AND LicenseRef-Custom","tags":["nes","c++"],"compatibility":["nes",["cc65@2.19","retro65"]]}),
        json!({"pak":1,"tags":["é","日本語"]}),
        json!({"pak":1,"license":"TODO","description":"","main":{},"use":[]}),
        json!({"pak":1,"license":"MIT OR (GPL-2.0-or-later WITH Classpath-exception-2.0)"}),
        json!({"pak":1,"license":"DocumentRef-other:LicenseRef-custom"}),
        json!({"pak":1,"files":[{"path":"a","for":false,"future":null},[{"path":"b","for":"nes","future":42}]],"scripts":{"postinstall":false},"dependencies":{"alias":{"pak":"github:a/b#main","future":[]}}}),
        json!({"pak":1,"dependencies":{"@a/b":{"path":"..//b","version":" ^1.x.X, >=1.2.3-alpha.0+build.01 ","git":"url","rev":"main","profile":"board"}}}),
        json!({"pak":1,"kinds":{"custom":[".x",".x"]}}),
    ] {
        assert!(
            manifest::parse(&value.to_string()).is_ok(),
            "valid case: {value}"
        );
        assert!(
            valid(schema, schema, &value),
            "schema rejected valid case: {value}"
        );
    }
}

fn check_invalid_shapes(schema: &Value) {
    for value in [
        json!(null),
        json!([]),
        json!({}),
        json!({"pak":2}),
        json!({"pak":"1"}),
    ] {
        rejected(schema, &value);
    }
    let fields = [
        ("name", json!("@Owner/name")),
        ("name", json!("@a/con")),
        ("name", json!("@a/b--c")),
        ("name", json!(format!("@a/{}", "a".repeat(65)))),
        ("version", json!("1.0")),
        ("version", json!("01.0.0")),
        ("version", json!("1.0.0-01")),
        ("description", json!("two\nlines")),
        ("description", json!("a".repeat(201))),
        ("license", json!(false)),
        ("tags", json!(["NES"])),
        ("tags", json!(["É"])),
        ("tags", json!(["Ⅰ"])),
        ("tags", json!([1])),
        ("main", json!("../escape")),
        ("main", json!({"c":1})),
        ("files", json!([[]])),
        ("files", json!([[["a"]]])),
        ("files", json!([{"kind":"include"}])),
        ("files", json!([{"path":"a","to":"../b"}])),
        ("files", json!(["/absolute"])),
        ("files", json!(["C:/drive"])),
        ("files", json!(["a\\b"])),
        ("files", json!(["a//b"])),
        ("files", json!(["a/./b"])),
        ("files", json!(["a\nb"])),
        ("profiles", json!({"board":"a.lib"})),
        ("profiles", json!({"":[]})),
        ("kinds", json!({"obj":".o"})),
        ("kinds", json!({"obj":[1]})),
        ("exclude", json!([1])),
        ("compatibility", json!([[]])),
        ("compatibility", json!([[["nes"]]])),
        ("compatibility", json!(["cc65@2.x"])),
        ("dependencies", json!({"libnes":"0.2"})),
        ("dependencies", json!({"@a/b":"^x"})),
        ("dependencies", json!({"alias":{"pak":"@a/b"}})),
        ("dependencies", json!({"alias":{"pak":"github:a/b@1#main"}})),
        ("dependencies", json!({"alias":{"pak":"github:a"}})),
        ("dependencies", json!({"alias":{"profile":"unrom"}})),
        (
            "dependencies",
            json!({"@a/b":{"pak":"@a/b@1","path":"../b"}}),
        ),
        ("dependencies", json!({"alias":{"path":"../b"}})),
        (
            "dependencies",
            json!({"alias":{"pak":"@a/b@1","version":"1"}}),
        ),
        ("dependencies", json!({"alias":{"pak":"file:/absolute"}})),
        ("peerDependencies", json!([])),
        ("use", json!([1])),
        ("glossary", json!({"lib":"libs"})),
        ("allowConflicts", json!(["libnes"])),
        ("overrides", json!({"@a/b":{}})),
        ("scripts", json!({"prepack":1})),
        ("homepage", json!(1)),
        ("readme", json!(1)),
    ];
    for (field, value) in fields {
        let mut document = json!({"pak":1});
        document[field] = value;
        rejected(schema, &document);
    }
}

fn check_manifest(schema: &Value, text: &str, location: &str) {
    let value: Value =
        serde_json::from_str(text).unwrap_or_else(|error| panic!("{location}: {error}"));
    let accepted = manifest::parse(text).is_ok();
    assert_eq!(
        valid(schema, schema, &value),
        accepted,
        "{location}: {value}"
    );
}

fn rejected(schema: &Value, value: &Value) {
    assert!(
        manifest::parse(&value.to_string()).is_err(),
        "reader accepted negative case: {value}"
    );
    assert!(
        !valid(schema, schema, value),
        "schema accepted negative case: {value}"
    );
}

fn visit(path: &Path, action: &mut impl FnMut(&Path)) {
    for entry in fs::read_dir(path).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            visit(&entry.path(), action);
        } else if kind.is_file()
            && (entry.file_name() == ".pak.json"
                || entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "md"))
        {
            action(&entry.path());
        }
    }
}

// The offline cache has no jsonschema crate. Fail closed if the schema gains a keyword.
fn audit(schema: &Value) {
    if schema.is_boolean() {
        return;
    }
    for (key, value) in schema.as_object().expect("schema object") {
        match key.as_str() {
            "$schema" | "title" | "description" | "$comment" | "type" | "const" | "required"
            | "minItems" | "maxItems" | "minProperties" | "minLength" | "maxLength" => {}
            "$ref" => {
                assert!(value.as_str().unwrap().starts_with("#/$defs/"));
            }
            "pattern" => {
                let _ = expression(&mut value.as_str().unwrap().chars().peekable());
            }
            "properties" | "patternProperties" | "$defs" => {
                for (pattern, child) in value.as_object().unwrap() {
                    if key == "patternProperties" {
                        let _ = expression(&mut pattern.chars().peekable());
                    }
                    audit(child);
                }
            }
            "items" | "additionalProperties" | "propertyNames" | "not" => audit(value),
            "anyOf" | "oneOf" | "allOf" => {
                for child in value.as_array().unwrap() {
                    audit(child);
                }
            }
            _ => panic!("unsupported schema keyword: {key}"),
        }
    }
}

fn valid(root: &Value, schema: &Value, value: &Value) -> bool {
    if let Some(result) = schema.as_bool() {
        return result;
    }
    schema
        .as_object()
        .unwrap()
        .iter()
        .all(|(key, rule)| match key.as_str() {
            "$ref" => valid(
                root,
                root.pointer(rule.as_str().unwrap().strip_prefix('#').unwrap())
                    .expect("local reference"),
                value,
            ),
            "type" => match rule.as_str().unwrap() {
                "object" => value.is_object(),
                "array" => value.is_array(),
                "string" => value.is_string(),
                "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
                other => panic!("unsupported type {other}"),
            },
            "const" => {
                value == rule
                    || (value.is_number() && rule.is_number() && value.as_f64() == rule.as_f64())
            }
            "minLength" => value
                .as_str()
                .is_none_or(|text| text.chars().count() as u64 >= rule.as_u64().unwrap()),
            "maxLength" => value
                .as_str()
                .is_none_or(|text| text.chars().count() as u64 <= rule.as_u64().unwrap()),
            "pattern" => value
                .as_str()
                .is_none_or(|text| matches_pattern(rule.as_str().unwrap(), text)),
            "minItems" => value
                .as_array()
                .is_none_or(|items| items.len() as u64 >= rule.as_u64().unwrap()),
            "maxItems" => value
                .as_array()
                .is_none_or(|items| items.len() as u64 <= rule.as_u64().unwrap()),
            "minProperties" => value
                .as_object()
                .is_none_or(|map| map.len() as u64 >= rule.as_u64().unwrap()),
            "items" => value
                .as_array()
                .is_none_or(|items| items.iter().all(|item| valid(root, rule, item))),
            "required" => value.as_object().is_none_or(|map| {
                rule.as_array()
                    .unwrap()
                    .iter()
                    .all(|key| map.contains_key(key.as_str().unwrap()))
            }),
            "propertyNames" => value
                .as_object()
                .is_none_or(|map| map.keys().all(|key| valid(root, rule, &json!(key)))),
            "properties" => value.as_object().is_none_or(|map| {
                rule.as_object()
                    .unwrap()
                    .iter()
                    .all(|(key, child)| map.get(key).is_none_or(|value| valid(root, child, value)))
            }),
            "patternProperties" => value.as_object().is_none_or(|map| {
                rule.as_object().unwrap().iter().all(|(pattern, child)| {
                    map.iter().all(|(key, value)| {
                        !matches_pattern(pattern, key) || valid(root, child, value)
                    })
                })
            }),
            "additionalProperties" => additional_properties(root, schema, rule, value),
            "anyOf" => rule
                .as_array()
                .unwrap()
                .iter()
                .any(|child| valid(root, child, value)),
            "oneOf" => {
                rule.as_array()
                    .unwrap()
                    .iter()
                    .filter(|child| valid(root, child, value))
                    .count()
                    == 1
            }
            "allOf" => rule
                .as_array()
                .unwrap()
                .iter()
                .all(|child| valid(root, child, value)),
            "not" => !valid(root, rule, value),
            _ => true, // audit rejects unknown keywords before validation.
        })
}

fn additional_properties(root: &Value, schema: &Value, rule: &Value, value: &Value) -> bool {
    value.as_object().is_none_or(|map| {
        map.iter().all(|(key, value)| {
            let named = schema
                .get("properties")
                .is_some_and(|properties| properties.get(key).is_some());
            let patterned = schema.get("patternProperties").is_some_and(|patterns| {
                patterns
                    .as_object()
                    .unwrap()
                    .keys()
                    .any(|pattern| matches_pattern(pattern, key))
            });
            named || patterned || valid(root, rule, value)
        })
    })
}

// Only the regular-expression subset used by this schema: no backreferences or flags.
#[derive(Debug)]
enum Expression {
    Character(char),
    Uppercase,
    Class(Vec<(char, char)>, bool),
    Start,
    End,
    Sequence(Vec<Self>),
    Choice(Vec<Self>),
    Repeat(Box<Self>, usize, usize),
    Negative(Box<Self>),
}

fn expression(input: &mut Peekable<Chars<'_>>) -> Expression {
    let mut choices = vec![sequence(input)];
    while input.next_if_eq(&'|').is_some() {
        choices.push(sequence(input));
    }
    Expression::Choice(choices)
}

fn sequence(input: &mut Peekable<Chars<'_>>) -> Expression {
    let mut parts = Vec::new();
    while input
        .peek()
        .is_some_and(|character| !matches!(character, ')' | '|'))
    {
        let mut part = match input.next().unwrap() {
            '^' => Expression::Start,
            '$' => Expression::End,
            '\\' => {
                if input.next_if_eq(&'p').is_some() {
                    assert_eq!(input.next(), Some('{'));
                    let mut property = String::new();
                    while input.peek().is_some_and(|character| *character != '}') {
                        property.push(input.next().unwrap());
                    }
                    assert_eq!(input.next(), Some('}'));
                    match property.as_str() {
                        "Uppercase" => Expression::Uppercase,
                        other => panic!("unsupported Unicode property {other}"),
                    }
                } else {
                    Expression::Character(escaped(input))
                }
            }
            '[' => {
                let negative = input.next_if_eq(&'^').is_some();
                let mut ranges = Vec::new();
                while input.peek() != Some(&']') {
                    let start = class_character(input);
                    let end = if input.peek() == Some(&'-') && input.clone().nth(1) != Some(']') {
                        input.next();
                        class_character(input)
                    } else {
                        start
                    };
                    ranges.push((start, end));
                }
                assert_eq!(input.next(), Some(']'));
                Expression::Class(ranges, negative)
            }
            '(' => {
                let negative = if input.next_if_eq(&'?').is_some() {
                    match input.next().unwrap() {
                        ':' => false,
                        '!' => true,
                        other => panic!("unsupported group {other}"),
                    }
                } else {
                    false
                };
                let nested = expression(input);
                assert_eq!(input.next(), Some(')'));
                if negative {
                    Expression::Negative(Box::new(nested))
                } else {
                    nested
                }
            }
            character => {
                assert!(
                    !".*+?{}".contains(character),
                    "unsupported regex atom {character}"
                );
                Expression::Character(character)
            }
        };
        let repeat = repetition(input);
        if let Some((minimum, maximum)) = repeat {
            part = Expression::Repeat(Box::new(part), minimum, maximum);
        }
        parts.push(part);
    }
    Expression::Sequence(parts)
}

fn repetition(input: &mut Peekable<Chars<'_>>) -> Option<(usize, usize)> {
    match input.peek() {
        Some('*') => {
            input.next();
            Some((0, usize::MAX))
        }
        Some('+') => {
            input.next();
            Some((1, usize::MAX))
        }
        Some('?') => {
            input.next();
            Some((0, 1))
        }
        Some('{') => {
            input.next();
            let minimum = number(input);
            let maximum = if input.next_if_eq(&',').is_some() {
                if input.peek() == Some(&'}') {
                    usize::MAX
                } else {
                    number(input)
                }
            } else {
                minimum
            };
            assert_eq!(input.next(), Some('}'));
            Some((minimum, maximum))
        }
        _ => None,
    }
}

fn number(input: &mut Peekable<Chars<'_>>) -> usize {
    let mut digits = String::new();
    while input.peek().is_some_and(char::is_ascii_digit) {
        digits.push(input.next().unwrap());
    }
    digits.parse().unwrap()
}

fn class_character(input: &mut Peekable<Chars<'_>>) -> char {
    match input.next().expect("closed character class") {
        '\\' => escaped(input),
        character => character,
    }
}

fn escaped(input: &mut Peekable<Chars<'_>>) -> char {
    match input.next().unwrap() {
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => {
            let digits: String = input.take(4).collect();
            char::from_u32(u32::from_str_radix(&digits, 16).unwrap()).unwrap()
        }
        character => {
            assert!(
                !character.is_ascii_alphanumeric(),
                "unsupported escape {character}"
            );
            character
        }
    }
}

fn matches_pattern(pattern: &str, text: &str) -> bool {
    let mut input = pattern.chars().peekable();
    let expression = expression(&mut input);
    assert!(input.next().is_none(), "unparsed pattern: {pattern}");
    let text: Vec<char> = text.chars().collect();
    (0..=text.len()).any(|start| !positions(&expression, &text, start).is_empty())
}

fn positions(expression: &Expression, text: &[char], start: usize) -> BTreeSet<usize> {
    match expression {
        Expression::Character(character) => {
            if text.get(start) == Some(character) {
                BTreeSet::from([start + 1])
            } else {
                BTreeSet::new()
            }
        }
        Expression::Uppercase => {
            if text
                .get(start)
                .is_some_and(|character| character.is_uppercase())
            {
                BTreeSet::from([start + 1])
            } else {
                BTreeSet::new()
            }
        }
        Expression::Class(ranges, negative) => {
            if text.get(start).is_some_and(|character| {
                ranges
                    .iter()
                    .any(|(low, high)| low <= character && character <= high)
                    != *negative
            }) {
                BTreeSet::from([start + 1])
            } else {
                BTreeSet::new()
            }
        }
        Expression::Start => {
            if start == 0 {
                BTreeSet::from([start])
            } else {
                BTreeSet::new()
            }
        }
        Expression::End => {
            if start == text.len() {
                BTreeSet::from([start])
            } else {
                BTreeSet::new()
            }
        }
        Expression::Negative(child) => {
            if positions(child, text, start).is_empty() {
                BTreeSet::from([start])
            } else {
                BTreeSet::new()
            }
        }
        Expression::Sequence(parts) => {
            parts.iter().fold(BTreeSet::from([start]), |starts, part| {
                starts
                    .into_iter()
                    .flat_map(|start| positions(part, text, start))
                    .collect()
            })
        }
        Expression::Choice(parts) => parts
            .iter()
            .flat_map(|part| positions(part, text, start))
            .collect(),
        Expression::Repeat(child, minimum, maximum) => {
            let mut current = BTreeSet::from([start]);
            let mut result = if *minimum == 0 {
                current.clone()
            } else {
                BTreeSet::new()
            };
            for count in 1..=(*maximum).min(text.len() + 1) {
                current = current
                    .into_iter()
                    .flat_map(|start| positions(child, text, start))
                    .collect();
                if current.is_empty() {
                    break;
                }
                if count >= *minimum {
                    result.extend(&current);
                }
            }
            result
        }
    }
}
