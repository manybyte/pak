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

use crate::lock::{Lock, Locked, NonEmpty, PackageVersion};
use crate::manifest::{self, Manifest};
use crate::pack;

use super::tree;

fn manifest(text: &str) -> Manifest {
    manifest::parse(text).unwrap().manifest
}

struct World {
    project: Manifest,
    lock: Lock,
    manifests: BTreeMap<PackageVersion, Manifest>,
}

impl World {
    fn new(project: &str) -> Self {
        Self {
            project: manifest(project),
            lock: Lock::default(),
            manifests: BTreeMap::new(),
        }
    }

    fn add(&mut self, key: &str, id: &str, source: &str, dependencies: &str) {
        let id = PackageVersion::parse(id).unwrap();
        let record = if let Some(repo) = source.strip_prefix("github:") {
            Locked::Github {
                repo: manifest::GithubRepo::parse(repo).unwrap(),
                cksum: pack::cksum(&[]),
                installed: None,
                rev: NonEmpty::new("abcdef0").unwrap(),
            }
        } else if let Some(path) = source.strip_prefix("file:") {
            Locked::File {
                path: manifest::DependencyPath::parse(path).unwrap(),
                cksum: pack::cksum(&[]),
                installed: None,
            }
        } else if let Some(path) = source.strip_prefix("path:") {
            Locked::Path {
                path: manifest::DependencyPath::parse(path).unwrap(),
                cksum: None,
                installed: None,
                git: None,
                rev: None,
            }
        } else {
            assert_eq!(source, "registry");
            Locked::Registry {
                cksum: pack::cksum(&[]),
                installed: None,
            }
        };
        self.lock.insert(id.clone(), record);
        self.lock
            .alias(NonEmpty::new(key).unwrap(), id.clone())
            .unwrap();
        self.manifests.insert(
            id,
            manifest(&format!(r#"{{"pak":1,"dependencies":{dependencies}}}"#)),
        );
    }

    fn lines(&self) -> Result<Vec<String>, String> {
        tree(&self.project, &self.lock, &self.manifests)
            .map(|lines| lines.iter().map(ToString::to_string).collect())
            .map_err(|error| error.to_string())
    }
}

#[test]
fn an_empty_installation_is_up_to_date() {
    for project in [
        r#"{"pak":1}"#,
        r#"{"pak":1,"dependencies":{"lib":{"pak":"github:acme/lib@1"}}}"#,
    ] {
        let world = World::new(project);
        assert_eq!(world.lines().unwrap(), ["up to date"]);
    }
}

#[test]
fn the_tree_shows_sources_profiles_and_shared_dependencies_once() {
    let mut world = World::new(
        r#"{"pak":1,"dependencies":{
            "left":{"pak":"github:acme/left@1"},
            "@acme/right":"1",
            "shared":{"pak":"github:acme/shared@1","profile":"unrom"},
            "archive":{"pak":"file:../archive.pak"},
            "pin":{"pak":"github:acme/pin#main"}
        }}"#,
    );
    world.add(
        "left",
        "@acme/left@1.0.0",
        "github:acme/left",
        r#"{"shared":{"pak":"github:acme/shared@1"}}"#,
    );
    world.add(
        "@acme/right",
        "@acme/right@1.0.0",
        "registry",
        r#"{"shared":{"pak":"github:acme/shared@1"}}"#,
    );
    world.add(
        "shared",
        "@acme/shared@1.2.0",
        "github:acme/shared",
        r#"{"@acme/leaf":{"path":"../leaf"}}"#,
    );
    world.add("leaf", "@acme/leaf@2.0.0", "path:../leaf", "{}");
    world.add(
        "archive",
        "@acme/archive@3.0.0",
        "file:../archive.pak",
        "{}",
    );
    world.add("pin", "@acme/pin@abcdef0", "github:acme/pin", "{}");
    assert_eq!(
        world.lines().unwrap(),
        [
            "listed left: @acme/left 1.0.0 (github:acme/left#abcdef0)",
            "  listed shared: @acme/shared 1.2.0 (github:acme/shared#abcdef0), profile unrom",
            "    listed @acme/leaf 2.0.0 (path:../leaf)",
            "listed @acme/right 1.0.0 (registry)",
            "  listed shared: @acme/shared 1.2.0 (already listed)",
            "listed shared: @acme/shared 1.2.0 (already listed)",
            "listed archive: @acme/archive 3.0.0 (file:../archive.pak)",
            "listed pin: @acme/pin abcdef0 (github:acme/pin#abcdef0)",
        ]
    );
}

#[test]
fn each_candidate_has_its_own_dependency_versions() {
    let mut world = World::new(
        r#"{"pak":1,"dependencies":{
        "old":{"pak":"github:acme/lib@1"},"new":{"pak":"github:acme/lib@2"}
    },"use":["new"]}"#,
    );
    world.add(
        "old",
        "@acme/lib@1.0.0",
        "github:acme/lib",
        r#"{"base":{"pak":"github:acme/base@1"}}"#,
    );
    world.add(
        "new",
        "@acme/lib@2.0.0",
        "github:acme/lib",
        r#"{"base":{"pak":"github:acme/base@2"}}"#,
    );
    world.add("base-old", "@acme/base@1.0.0", "github:acme/base", "{}");
    world.add("base-new", "@acme/base@2.0.0", "github:acme/base", "{}");
    assert_eq!(
        world.lines().unwrap(),
        [
            "listed old: @acme/lib 1.0.0 (github:acme/lib#abcdef0)",
            "  listed base: @acme/base 1.0.0 (github:acme/base#abcdef0)",
            "listed new: @acme/lib 2.0.0 (github:acme/lib#abcdef0)",
            "  listed base: @acme/base 2.0.0 (github:acme/base#abcdef0)",
        ]
    );
}

#[test]
fn cycles_stop_at_a_reference_to_the_first_visit() {
    let mut world = World::new(r#"{"pak":1,"dependencies":{"a":{"pak":"file:../a.pak"}}}"#);
    world.add(
        "a",
        "@acme/a@1.0.0",
        "file:../a.pak",
        r#"{"b":{"pak":"file:../b.pak"}}"#,
    );
    world.add(
        "b",
        "@acme/b@1.0.0",
        "file:../b.pak",
        r#"{"a":{"pak":"file:../a.pak"}}"#,
    );
    assert_eq!(
        world.lines().unwrap(),
        [
            "listed a: @acme/a 1.0.0 (file:../a.pak)",
            "  listed b: @acme/b 1.0.0 (file:../b.pak)",
            "    listed a: @acme/a 1.0.0 (already listed)",
        ]
    );
}

#[test]
fn incomplete_installations_name_the_dependency() {
    let mut world = World::new(
        r#"{"pak":1,"dependencies":{"a":{"pak":"file:../a.pak"},"absent":{"pak":"file:../absent.pak"}}}"#,
    );
    world.add("a", "@acme/a@1.0.0", "file:../a.pak", "{}");
    assert_eq!(world.lines().unwrap_err(), "absent isn't installed");
    world.project = manifest(r#"{"pak":1,"dependencies":{"a":{"pak":"file:../a.pak"}}}"#);
    world.manifests.clear();
    assert_eq!(world.lines().unwrap_err(), "a isn't installed");
    world.manifests.insert(
        PackageVersion::parse("@acme/a@1.0.0").unwrap(),
        manifest(r#"{"pak":1,"dependencies":{"leaf":{"pak":"file:../missing.pak"}}}"#),
    );
    assert_eq!(world.lines().unwrap_err(), "leaf isn't installed");
}

#[test]
fn aliases_and_profiles_cannot_inject_terminal_lines() {
    let mut world = World::new(
        r#"{"pak":1,"dependencies":{"a\n\u001b":{"pak":"file:../a.pak","profile":"x\n\u001b"}}}"#,
    );
    world.add("a\n\u{1b}", "@acme/a@1.0.0", "file:../a.pak", "{}");
    assert_eq!(
        world.lines().unwrap(),
        [r"listed a\u{a}\u{1b}: @acme/a 1.0.0 (file:../a.pak), profile x\u{a}\u{1b}"]
    );
}
