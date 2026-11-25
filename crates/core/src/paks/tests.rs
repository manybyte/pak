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

use super::{
    Cycle, Dependency, IncludeEntry, InstallState, Installed, Location, Present, Problem,
    include_view, paths, plan, resolve, warnings,
};
use crate::install::{Package, Unpacked};
use crate::lock::{Lock, Locked, PackageVersion};
use crate::manifest::{self, DependencyPath, Manifest, PackageName};
use crate::pack::{ArchivePath, Build, HeaderFolder};

fn name(text: &str) -> PackageName {
    PackageName::parse(text).unwrap()
}

fn version(text: &str) -> crate::lock::Version {
    crate::lock::Version::parse(text).unwrap()
}

fn path(text: &str) -> ArchivePath {
    ArchivePath::parse(text).unwrap()
}

fn manifest(text: &str) -> Manifest {
    manifest::parse(text).unwrap().manifest
}

/// A package `@manybyte/<short>` at 1.0.0 depending on each of `on` through a path dependency.
fn depending(short: &str, on: &[&str]) -> Manifest {
    let dependencies: Vec<String> = on
        .iter()
        .map(|other| format!(r#""@manybyte/{other}": {{ "path": "../{other}" }}"#))
        .collect();
    manifest(&format!(
        r#"{{ "pak": 1, "name": "@manybyte/{short}", "version": "1.0.0",
            "dependencies": {{ {} }} }}"#,
        dependencies.join(", ")
    ))
}

/// A build whose only file is `lib/<short>.lib`, of kind `lib`.
fn lib_build(short: &str) -> Build {
    Build {
        files: vec![path(".pak.json"), path(&format!("lib/{short}.lib"))],
        headers: Vec::new(),
        listed: vec![(path(&format!("lib/{short}.lib")), Some("lib".to_owned()))],
        warnings: Vec::new(),
    }
}

struct Linked {
    name: PackageName,
    version: crate::lock::Version,
    manifest: Manifest,
    build: Build,
}

fn linked(short: &str, on: &[&str]) -> Linked {
    Linked {
        name: name(&format!("@manybyte/{short}")),
        version: version("1.0.0"),
        manifest: depending(short, on),
        build: lib_build(short),
    }
}

fn installed(linked: &[Linked]) -> Vec<Installed<'_>> {
    linked
        .iter()
        .map(|package| Installed {
            name: &package.name,
            version: &package.version,
            manifest: &package.manifest,
            build: &package.build,
        })
        .collect()
}

#[test]
fn paths_list_each_package_before_the_packages_it_depends_on() {
    let linked = [linked("libnes", &[]), linked("libsnd", &["libnes"])];
    assert_eq!(
        paths("lib", &BTreeMap::new(), &installed(&linked)).unwrap(),
        [
            ".paks/@manybyte/libsnd@1.0.0/lib/libsnd.lib",
            ".paks/@manybyte/libnes@1.0.0/lib/libnes.lib",
        ]
    );
}

#[test]
fn paths_keep_the_given_order_between_packages_that_dont_depend_on_each_other() {
    let linked = [linked("libsnd", &[]), linked("libnes", &[])];
    assert_eq!(
        paths("lib", &BTreeMap::new(), &installed(&linked)).unwrap(),
        [
            ".paks/@manybyte/libsnd@1.0.0/lib/libsnd.lib",
            ".paks/@manybyte/libnes@1.0.0/lib/libnes.lib",
        ]
    );
}

#[test]
fn paths_fail_when_packages_depend_on_each_other_in_a_cycle() {
    let linked = [
        linked("libnes", &["libsnd"]),
        linked("libsnd", &["libnes"]),
        linked("libgfx", &[]),
    ];
    let error = paths("lib", &BTreeMap::new(), &installed(&linked)).unwrap_err();
    assert_eq!(
        error,
        Cycle(vec![name("@manybyte/libnes"), name("@manybyte/libsnd")])
    );
    assert_eq!(
        error.to_string(),
        "@manybyte/libnes and @manybyte/libsnd depend on each other in a circle, so pak can't put them in order"
    );
}

#[test]
fn paths_match_a_kind_through_the_project_glossary() {
    let linked = [linked("libnes", &[])];
    let mut glossary = BTreeMap::new();
    glossary.insert(
        "lib".to_owned(),
        vec!["libs".to_owned(), "library".to_owned()],
    );
    assert_eq!(
        paths("libs", &glossary, &installed(&linked)).unwrap(),
        [".paks/@manybyte/libnes@1.0.0/lib/libnes.lib"]
    );
    assert_eq!(
        paths("library", &glossary, &installed(&linked)).unwrap(),
        [".paks/@manybyte/libnes@1.0.0/lib/libnes.lib"]
    );
}

#[test]
fn paths_match_no_other_name_without_a_glossary() {
    let linked = [linked("libnes", &[])];
    assert_eq!(
        paths("libs", &BTreeMap::new(), &installed(&linked)).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn paths_give_the_include_roots_for_a_name_of_include() {
    let mut linked = [
        linked("libnes", &[]),
        linked("libsnd", &["libnes"]),
        linked("assets", &[]),
    ];
    linked[0].build.headers = vec![
        header("inc", &["nes/sys.inc"]),
        header("include", &["nes/sys.h"]),
    ];
    linked[1].build.headers = vec![header("inc", &["snd.inc"])];
    let mut glossary = BTreeMap::new();
    glossary.insert("include".to_owned(), vec!["headers".to_owned()]);
    assert_eq!(
        paths("headers", &glossary, &installed(&linked)).unwrap(),
        [".paks/.short", ".paks"]
    );
}

fn header(folder: &str, files: &[&str]) -> HeaderFolder {
    HeaderFolder {
        folder: path(folder),
        files: files.iter().map(|file| path(file)).collect(),
    }
}

#[test]
fn include_view_stubs_clashes_and_keeps_unique_paths_as_links() {
    let mut linked = [linked("libnes", &[]), linked("nes", &[])];
    linked[0].build.headers = vec![
        header("inc", &["nes/defs.h", "nes/sys.inc"]),
        header("include", &["nes/defs.h", "nes/sys.h"]),
    ];
    linked[1].build.headers = vec![header("inc", &["sys.inc", "NES/sys.h"])];
    let view = include_view(&installed(&linked));
    let messages: Vec<_> = view.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [
            r#"two files have nes/defs.h: include "@manybyte/libnes/nes/defs.h" or "@manybyte/libnes@1.0.0/include/nes/defs.h" instead"#,
            r#"two packages have nes/sys.h: include "@manybyte/libnes@1.0.0/include/nes/sys.h" or "@manybyte/nes/NES/sys.h" instead"#,
        ]
    );
    assert!(matches!(
        &view.entries[&path("nes/defs.h")],
        IncludeEntry::Stub(text) if text.lines().any(|line| line == r#"#error two files have nes/defs.h: replace your include with #include "@manybyte/libnes/nes/defs.h" or #include "@manybyte/libnes@1.0.0/include/nes/defs.h""#)
    ));
    assert!(matches!(
        view.entries[&path("nes/sys.h")],
        IncludeEntry::Stub(_)
    ));
    assert_eq!(
        view.entries[&path("nes/sys.inc")],
        IncludeEntry::Link("../../@manybyte/libnes/nes/sys.inc".to_owned())
    );
    assert_eq!(
        view.entries[&path("sys.inc")],
        IncludeEntry::Link("../@manybyte/nes/sys.inc".to_owned())
    );
}

#[test]
fn include_warnings_name_a_file_that_is_a_folder_in_another_root_of_its_package() {
    let mut linked = [linked("libnes", &[])];
    linked[0].build.headers = vec![header("inc", &["nes"]), header("include", &["NES/sys.h"])];
    let view = include_view(&installed(&linked));
    assert_eq!(
        view.entries,
        BTreeMap::from([(
            path("NES/sys.h"),
            IncludeEntry::Link("../../@manybyte/libnes@1.0.0/include/NES/sys.h".to_owned())
        )])
    );
    let messages: Vec<_> = warnings(&installed(&linked), &manifest(r#"{"pak":1}"#))
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        messages,
        ["nes is also a folder: write @manybyte/libnes/nes"]
    );
}

/// The project folder of `@manybyte/libnes` 0.2.1 as copied with `profile_file`.
fn libnes_folder(profile_file: &str) -> Package {
    let text = r#"{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1",
        "files": ["lib"],
        "profiles": { "nrom": ["cfg/nrom.cfg"], "unrom": ["cfg/unrom.cfg"] } }"#;
    Package::from_files(vec![
        Unpacked {
            path: path(".pak.json"),
            bytes: text.as_bytes().to_vec(),
        },
        Unpacked {
            path: path("lib/libnes.lib"),
            bytes: b"lib".to_vec(),
        },
        Unpacked {
            path: path(profile_file),
            bytes: profile_file.as_bytes().to_vec(),
        },
    ])
    .unwrap()
}

fn libnes_id() -> PackageVersion {
    PackageVersion {
        name: name("@manybyte/libnes"),
        version: version("0.2.1"),
    }
}

/// A lock recording the folder `../libnes` copied as `was` and the files found on disk.
fn installed_as(was: &Package) -> (Lock, InstallState) {
    let mut lock = Lock::default();
    lock.insert(
        libnes_id(),
        Locked::Path {
            path: DependencyPath::parse("../libnes").unwrap(),
            cksum: Some(was.cksum.clone()),
            installed: None,
            git: None,
            rev: None,
        },
    );
    let paths: Vec<_> = was.files.iter().map(|file| &file.path).collect();
    let present = Present {
        cksum: was.cksum.clone(),
        profile: super::installed_profile(&was.manifest, &Manifest::default(), &paths),
    };
    let state = InstallState {
        present: BTreeMap::from([(libnes_id(), present)]),
        ..InstallState::default()
    };
    (lock, state)
}

fn folder_plan(present: bool, locked: bool) -> Result<super::Plan, super::Error> {
    let (lock, mut state) = installed_as(&libnes_folder("cfg/nrom.cfg"));
    let now = libnes_folder("cfg/unrom.cfg");
    let source = Location::Folder(DependencyPath::parse("../libnes").unwrap());
    let dependency = Dependency {
        key: "@manybyte/libnes",
        source: &source,
        profile: Some("unrom"),
        package: &now,
        installed: None,
        wants: None,
        refreshed: false,
    };
    if !present {
        state.present.clear();
    }
    plan(&[dependency], Some(&lock), &state, locked, &[])
}

#[test]
fn a_folder_switching_profile_installs_with_the_profile_it_was() {
    let plan = folder_plan(true, false).unwrap();
    let lines: Vec<String> = plan
        .lines
        .iter()
        .map(|line| line.text.to_string())
        .collect();
    assert_eq!(
        lines,
        ["installed @manybyte/libnes 0.2.1, profile unrom (was nrom)"]
    );
    assert_eq!(plan.packages, [(libnes_id(), true)]);
    assert!(plan.saves_lock);
}

#[test]
fn a_folder_switching_profile_is_recreated_when_paks_lost_it() {
    let plan = folder_plan(false, false).unwrap();
    let lines: Vec<String> = plan
        .lines
        .iter()
        .map(|line| line.text.to_string())
        .collect();
    assert_eq!(lines, ["updated @manybyte/libnes 0.2.1: ../libnes changed"]);
    assert_eq!(plan.packages, [(libnes_id(), true)]);
}

#[test]
fn a_folder_switching_profile_fails_locked_as_a_profile_change() {
    let error = folder_plan(true, true).unwrap_err();
    assert_eq!(
        error.problems(),
        [Problem::ProfileChanged {
            key: "@manybyte/libnes".to_owned()
        }]
    );
    assert_eq!(
        error.problems()[0].to_string(),
        "pak.lock is out of date: @manybyte/libnes now uses another profile"
    );
    assert_eq!(
        resolve(&error).to_string(),
        "pak install, then commit pak.lock"
    );
}

#[test]
fn a_folder_whose_files_changed_reads_as_updated() {
    let mut was = libnes_folder("cfg/unrom.cfg");
    was.cksum = libnes_folder("cfg/nrom.cfg").cksum;
    let (lock, state) = installed_as(&was);
    let now = libnes_folder("cfg/unrom.cfg");
    let source = Location::Folder(DependencyPath::parse("../libnes").unwrap());
    let dependency = Dependency {
        key: "@manybyte/libnes",
        source: &source,
        profile: Some("unrom"),
        package: &now,
        installed: None,
        wants: None,
        refreshed: false,
    };
    let plan = plan(&[dependency], Some(&lock), &state, false, &[]).unwrap();
    let lines: Vec<String> = plan
        .lines
        .iter()
        .map(|line| line.text.to_string())
        .collect();
    assert_eq!(lines, ["updated @manybyte/libnes 0.2.1: ../libnes changed"]);
    let error = super::plan(&[dependency], Some(&lock), &state, true, &[]).unwrap_err();
    assert_eq!(
        error.problems(),
        [Problem::Changed {
            path: DependencyPath::parse("../libnes").unwrap()
        }]
    );
}

#[test]
fn three_dependencies_on_one_folder_package_read_as_one_error_naming_all_keys() {
    let now = libnes_folder("cfg/unrom.cfg");
    let source = Location::Folder(DependencyPath::parse("../libnes").unwrap());
    let dependencies: Vec<Dependency<'_>> = ["a", "b", "c"]
        .into_iter()
        .map(|key| Dependency {
            key,
            source: &source,
            profile: Some("unrom"),
            package: &now,
            installed: None,
            wants: None,
            refreshed: false,
        })
        .collect();
    let error = plan(&dependencies, None, &InstallState::default(), false, &[]).unwrap_err();
    let lines: Vec<String> = error.problems().iter().map(ToString::to_string).collect();
    assert_eq!(
        lines,
        ["a, b and c are all @manybyte/libnes, and a build can use only one libnes"]
    );
    assert_eq!(
        resolve(&error).to_string(),
        "remove one of them from .pak.json"
    );
}
