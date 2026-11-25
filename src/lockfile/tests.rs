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

use std::fs;
use std::path::PathBuf;

use pak_core::lock;

use super::{read, save};

/// An empty project folder of the test's own, so tests running at once never share one.
fn project(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pak-lockfile-{test}-{}", std::process::id()));
    // A folder a killed run left behind; none is the usual case.
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("project folder created");
    folder
}

const LOCK: &str = r#"{
  "lockVersion": 1,
  "packages": {
    "@shawn/libnes@0.2.0": { "source": "registry", "cksum": "sha256:e7b15eb4de578cb26ec0770742453e3a0ebebc755b6007db1da991c0cd9bbd54" }
  },
  "aliases": {}
}
"#;

#[test]
fn a_project_with_no_lockfile_has_none() {
    assert_eq!(
        read(&project("none")).expect("no lockfile is no error"),
        None
    );
}

#[test]
fn a_saved_lockfile_reads_back_the_same() {
    let root = project("saved");
    let locked = lock::parse(LOCK).expect("test lockfile reads");
    save(&root, &locked).expect("lockfile saved");

    assert_eq!(
        fs::read_to_string(root.join("pak.lock")).expect("pak.lock exists"),
        LOCK
    );
    assert_eq!(read(&root).expect("lockfile reads"), Some(locked));
}

#[test]
#[ignore = "needs a small disk: set PAK_SMALL_DISK"]
fn saving_onto_a_full_disk_fails_and_keeps_the_older_lockfile() {
    let disk =
        std::env::var_os("PAK_SMALL_DISK").expect("PAK_SMALL_DISK names a folder on a small disk");
    let root = PathBuf::from(disk).join(format!("pak-lockfile-full-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("project folder made on the small disk");
    save(&root, &lock::parse(LOCK).expect("test lockfile reads")).expect("first lockfile saved");
    let free = fs4::available_space(&root).expect("free space read");
    let mut big = lock::parse(LOCK).expect("test lockfile reads");
    let record = big.packages().values().next().expect("one package").clone();
    // Each package's line is over 100 bytes, so this is twice the free space or more.
    for index in 0..free / 50 {
        let id = lock::PackageVersion::parse(&format!("@shawn/p{index}@1.0.0")).expect("valid");
        big.insert(id, record.clone());
    }

    assert!(save(&root, &big).is_err());
    assert_eq!(
        fs::read_to_string(root.join("pak.lock")).expect("pak.lock still there"),
        LOCK
    );
    assert_eq!(
        fs::read_dir(&root).expect("folder lists").count(),
        1,
        "no partial file left"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_broken_lockfile_is_reported_and_left_as_it_is() {
    let root = project("broken");
    fs::write(root.join("pak.lock"), "{ not json").expect("broken lockfile written");

    let failure = read(&root).expect_err("a broken lockfile fails");
    let errors: Vec<String> = failure.errors().iter().map(ToString::to_string).collect();
    assert_eq!(errors, ["pak.lock is damaged"]);
    assert_eq!(
        fs::read_to_string(root.join("pak.lock")).expect("pak.lock still there"),
        "{ not json"
    );
}

#[test]
fn a_problem_in_a_field_says_the_file_is_damaged() {
    let root = project("field");
    let broken = LOCK.replace(
        r#", "cksum": "sha256:e7b15eb4de578cb26ec0770742453e3a0ebebc755b6007db1da991c0cd9bbd54""#,
        "",
    );
    fs::write(root.join("pak.lock"), broken).expect("broken lockfile written");

    let failure = read(&root).expect_err("a lockfile missing its checksum fails");
    let errors: Vec<String> = failure.errors().iter().map(ToString::to_string).collect();
    assert_eq!(errors, ["pak.lock is damaged"]);
}

#[test]
fn a_lockfile_from_a_newer_pak_says_to_update_pak() {
    let root = project("newer");
    fs::write(
        root.join("pak.lock"),
        r#"{"lockVersion": 2, "packages": {}}"#,
    )
    .expect("newer lockfile written");

    let failure = read(&root).expect_err("a newer lockfile fails");
    let errors: Vec<String> = failure.errors().iter().map(ToString::to_string).collect();
    assert_eq!(errors, ["pak.lock needs a newer pak"]);
    assert_eq!(
        failure.next_step().map(ToString::to_string).as_deref(),
        Some("update pak")
    );
}
