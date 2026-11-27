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

//! Runs the stories in `tests/stories/`: each one sets up a folder, runs `pak` the way a person
//! would, and checks what they would see. `tests/stories/README.md` describes the format.
//!
//! A story is switched on by removing its `#[ignore]` once the work it describes is built.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! stories {
    ($($test:ident = $file:literal $(, $ignore:literal)?;)*) => {
        $(
            #[test]
            $(#[ignore = $ignore])?
            fn $test() {
                run($file);
            }
        )*

        const FILES: &[&str] = &[$($file),*];
    };
}

stories! {
    s01_init_a_project = "01-init-a-project";
    s02_init_a_library = "02-init-a-library";
    s03_init_where_one_exists = "03-init-where-one-exists";
    s04_pack_libnes = "04-pack-libnes";
    s05_pack_leaves_out_what_never_ships = "05-pack-leaves-out-what-never-ships";
    s06_pack_with_files_missing = "06-pack-with-files-missing";
    s07_pack_two_files_one_place = "07-pack-two-files-one-place";
    s08_pack_a_project_with_no_name = "08-pack-a-project-with-no-name";
    s09_prepack_builds_first = "09-prepack-builds-first";
    s10_add_from_github = "10-add-from-github";
    s11_add_without_a_profile = "11-add-without-a-profile";
    s12_paths_for_the_build = "12-paths-for-the-build";
    s13_a_new_release = "13-a-new-release";
    s14_ci_with_locked = "14-ci-with-locked";
    s15_a_library_pins_exact_versions = "15-a-library-pins-exact-versions";
    s16_repo_without_version_tags = "16-repo-without-version-tags";
    s17_tag_holds_another_version = "17-tag-holds-another-version";
    s18_repo_without_its_pak_file = "18-repo-without-its-pak-file";
    s19_typos_and_missing_versions = "19-typos-and-missing-versions";
    s20_prerelease_tags = "20-prerelease-tags";
    s21_hand_edited_package = "21-hand-edited-package";
    s22_two_versions_need_use = "22-two-versions-need-use";
    s23_version_conflict = "23-version-conflict";
    s24_hostile_archives = "24-hostile-archives";
    s25_remove = "25-remove";
    s26_fork_with_its_own_name = "26-fork-with-its-own-name";
    s27_fork_that_kept_the_name = "27-fork-that-kept-the-name";
    s28_same_header_in_two_packages = "28-same-header-in-two-packages";
    s29_two_packages_share_one_libnes = "29-two-packages-share-one-libnes";
    s30_add_a_local_pak_file = "30-add-a-local-pak-file";
    s31_add_a_local_folder = "31-add-a-local-folder";
    s32_pack_names_some_systems_refuse = "32-pack-names-some-systems-refuse";
    s33_install_several_pak_files = "33-install-several-pak-files";
    s34_local_package_folder = "34-local-package-folder";
    s35_local_package_kind_paths = "35-local-package-kind-paths";
    s36_verify_local_install = "36-verify-local-install";
    s37_check_include_warnings = "37-check-include-warnings";
    s38_check_linked_twice = "38-check-linked-twice";
    s39_check_clean_project = "39-check-clean-project";
    s40_check_alternatives = "40-check-alternatives";
    s41_check_accepted_conflict = "41-check-accepted-conflict";
    s42_unknown_field_warns_everywhere = "42-unknown-field-warns-everywhere";
    s43_remove_local = "43-remove-local";
    s44_local_candidates = "44-local-candidates";
    s45_update_local = "45-update-local";
    s46_local_source_conflict = "46-local-source-conflict";
    s47_list = "47-list";
    s48_info = "48-info";
    s49_create = "49-create";
    s50_help = "50-help";
    s51_install_starts_a_project = "51-install-starts-a-project";
    s52_override_a_dependencys_dependency = "52-override-a-dependencys-dependency";
}

#[test]
fn outdated_reports_requirement_bounds_and_aliases_without_writing() {
    let sandbox = std::env::temp_dir().join(format!("pak-outdated-bounds-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    copy_folder(&stories_dir().join("fixtures/github-libnes"), &sandbox);
    write_file(&sandbox.join(".pak.json"), br#"{"pak":1}"#);
    pack_fake_repos(&sandbox);
    let mut cwd = sandbox.clone();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak install github:manybyte/libnes@=0.2.0 --profile unrom\nadded libnes: @manybyte/libnes 0.2.0, profile unrom (tag v0.2.0)\n",
    );
    write_file(&sandbox.join("github/manybyte/libnes/refs"), b"default main\nmain 3c4d5e6\nv0.2.0 2b3c4d5\nv0.2.1 3c4d5e6\nv0.3.0 4d5e6f7\nv0.4.0-beta.1 5e6f7a8\nrelease-9 6f7a8b9\n");
    write_file(
        &sandbox.join(".pak.json"),
        br#"{"pak":1,"dependencies":{
        "stable":{"pak":"github:manybyte/libnes@0.2","profile":"unrom"},
        "exact":{"pak":"github:manybyte/libnes@=0.2.0","profile":"unrom"},
        "beta":{"pak":"github:manybyte/libnes@0.4.0-beta.1","profile":"unrom"}
    }}"#,
    );
    let mut lock: serde_json::Value =
        serde_json::from_slice(&fs::read(sandbox.join("pak.lock")).unwrap()).unwrap();
    lock["aliases"] = serde_json::json!({"stable":"@manybyte/libnes@0.2.0","exact":"@manybyte/libnes@0.2.0","beta":"@manybyte/libnes@0.2.0"});
    write_file(
        &sandbox.join("pak.lock"),
        serde_json::to_string(&lock).unwrap().as_bytes(),
    );
    let manifest_before = fs::read(sandbox.join(".pak.json")).unwrap();
    let lock_before = fs::read(sandbox.join("pak.lock")).unwrap();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak outdated\noutdated @manybyte/libnes (as stable): current 0.2.0, wanted 0.2.1, latest 0.3.0\noutdated @manybyte/libnes (as exact): current 0.2.0, wanted 0.2.0, latest 0.3.0\noutdated @manybyte/libnes (as beta): current 0.2.0, wanted 0.4.0-beta.1, latest 0.4.0-beta.1\n",
    );
    assert_eq!(
        fs::read(sandbox.join(".pak.json")).unwrap(),
        manifest_before
    );
    assert_eq!(fs::read(sandbox.join("pak.lock")).unwrap(), lock_before);
    assert!(!sandbox.join(".paks/@manybyte/libnes@0.2.1").exists());
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn outdated_detects_local_rebuilds_at_the_same_version() {
    let sandbox = std::env::temp_dir().join(format!("pak-outdated-local-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    write_file(&sandbox.join(".pak.json"), br#"{"pak":1}"#);
    write_file(
        &sandbox.join("folder/.pak.json"),
        br#"{"pak":1,"name":"@acme/folder","version":"1.0.0","files":["src"]}"#,
    );
    write_file(&sandbox.join("folder/src/code.s"), b"old folder");
    write_file(
        &sandbox.join("file/.pak.json"),
        br#"{"pak":1,"name":"@acme/file","version":"1.0.0","files":["src"]}"#,
    );
    write_file(&sandbox.join("file/src/code.s"), b"old file");
    assert_eq!(shell(&sandbox, &sandbox.join("file"), "pak it").0, 0);
    let mut cwd = sandbox.clone();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak install ./folder ./file/file.pak\nadded @acme/folder 1.0.0 (./folder)\nadded file: @acme/file 1.0.0 (./file/file.pak)\n$ pak outdated\nup to date\n",
    );
    write_file(&sandbox.join("folder/src/code.s"), b"new folder");
    write_file(&sandbox.join("file/src/code.s"), b"new file");
    assert_eq!(shell(&sandbox, &sandbox.join("file"), "pak it").0, 0);
    let lock_before = fs::read(sandbox.join("pak.lock")).unwrap();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak outdated\noutdated @acme/folder: current 1.0.0, wanted 1.0.0, latest 1.0.0 (./folder changed)\noutdated @acme/file: current 1.0.0, wanted 1.0.0, latest 1.0.0 (./file/file.pak changed)\n",
    );
    assert_eq!(fs::read(sandbox.join("pak.lock")).unwrap(), lock_before);
    assert_eq!(
        fs::read(sandbox.join(".paks/@acme/folder@1.0.0/src/code.s")).unwrap(),
        b"old folder"
    );
    assert_eq!(
        fs::read(sandbox.join(".paks/@acme/file@1.0.0/src/code.s")).unwrap(),
        b"old file"
    );
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn outdated_requires_an_installed_dependency() {
    let sandbox = std::env::temp_dir().join(format!("pak-outdated-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    write_file(
        &sandbox.join(".pak.json"),
        br#"{"pak":1,"dependencies":{"libnes":{"pak":"github:manybyte/libnes@0.2"}}}"#,
    );
    let mut cwd = sandbox.clone();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak outdated\nerror: libnes isn't installed\nresolve: pak install\n[exit 1]\n",
    );
    assert!(!sandbox.join("pak.lock").exists());
    assert!(!sandbox.join(".paks").exists());
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn why_reports_shared_deep_chains_and_aliases_without_writing() {
    let sandbox = std::env::temp_dir().join(format!("pak-why-chains-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    write_file(
        &sandbox.join(".pak.json"),
        br#"{"pak":1,"dependencies":{
            "left":{"pak":"github:acme/left@1"},
            "right":{"pak":"github:acme/right@1"},
            "shared":{"pak":"github:acme/unrelated@1"}
        }}"#,
    );
    write_file(
        &sandbox.join(".paks/@acme/left@1.0.0/.pak.json"),
        br#"{"pak":1,"name":"@acme/left","version":"1.0.0","files":[],"dependencies":{"shared":{"pak":"github:acme/shared@1"}}}"#,
    );
    write_file(
        &sandbox.join(".paks/@acme/right@1.0.0/.pak.json"),
        br#"{"pak":1,"name":"@acme/right","version":"1.0.0","files":[],"dependencies":{"shared":{"pak":"github:acme/shared@1"}}}"#,
    );
    write_file(
        &sandbox.join(".paks/@acme/shared@1.0.0/.pak.json"),
        br#"{"pak":1,"name":"@acme/shared","version":"1.0.0","files":[],"dependencies":{"leaf":{"pak":"github:acme/leaf@1"}}}"#,
    );
    write_file(
        &sandbox.join(".paks/@acme/leaf@1.0.0/.pak.json"),
        br#"{"pak":1,"name":"@acme/leaf","version":"1.0.0","files":[]}"#,
    );
    write_file(
        &sandbox.join(".paks/@acme/unrelated@1.0.0/.pak.json"),
        br#"{"pak":1,"name":"@acme/unrelated","version":"1.0.0","files":[]}"#,
    );
    let mut lock = pak_core::lock::Lock::default();
    for name in ["left", "right", "shared", "leaf", "unrelated"] {
        let id = pak_core::lock::PackageVersion::parse(&format!("@acme/{name}@1.0.0")).unwrap();
        lock.insert(
            id.clone(),
            pak_core::lock::Locked::Github {
                repo: pak_core::manifest::GithubRepo::parse(&format!("acme/{name}")).unwrap(),
                cksum: pak_core::pack::cksum(&[]),
                installed: None,
                rev: pak_core::lock::NonEmpty::new("abcdef0").unwrap(),
            },
        );
    }
    lock.alias(
        pak_core::lock::NonEmpty::new("left").unwrap(),
        pak_core::lock::PackageVersion::parse("@acme/left@1.0.0").unwrap(),
    )
    .unwrap();
    lock.alias(
        pak_core::lock::NonEmpty::new("right").unwrap(),
        pak_core::lock::PackageVersion::parse("@acme/right@1.0.0").unwrap(),
    )
    .unwrap();
    lock.alias(
        pak_core::lock::NonEmpty::new("shared").unwrap(),
        pak_core::lock::PackageVersion::parse("@acme/unrelated@1.0.0").unwrap(),
    )
    .unwrap();
    write_file(&sandbox.join("pak.lock"), lock.to_text().as_bytes());
    let manifest_before = fs::read(sandbox.join(".pak.json")).unwrap();
    let lock_before = fs::read(sandbox.join("pak.lock")).unwrap();
    let mut layout_before = Vec::new();
    list_files(&sandbox, &sandbox.join(".paks"), &mut layout_before);
    layout_before.sort();
    let mut cwd = sandbox.clone();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak why @acme/leaf\nrequired this project → left wants github:acme/left@1 → @acme/left 1.0.0 → shared wants github:acme/shared@1 → @acme/shared 1.0.0 → leaf wants github:acme/leaf@1 → @acme/leaf 1.0.0\nrequired this project → right wants github:acme/right@1 → @acme/right 1.0.0 → shared wants github:acme/shared@1 → @acme/shared 1.0.0 → leaf wants github:acme/leaf@1 → @acme/leaf 1.0.0\n$ pak why shared\nrequired this project → shared wants github:acme/unrelated@1 → @acme/unrelated 1.0.0\n$ pak why @acme/orphan\nerror: @acme/orphan is not a dependency of this project\nresolve: pak install @acme/orphan\n[exit 1]\n",
    );
    assert_eq!(
        fs::read(sandbox.join(".pak.json")).unwrap(),
        manifest_before
    );
    assert_eq!(fs::read(sandbox.join("pak.lock")).unwrap(), lock_before);
    expect_tree(&sandbox, ".paks", &layout_before);
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn why_reports_missing_installation_and_bad_arguments() {
    let sandbox = std::env::temp_dir().join(format!("pak-why-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    write_file(
        &sandbox.join(".pak.json"),
        br#"{"pak":1,"dependencies":{"libnes":{"pak":"github:manybyte/libnes@0.2"}}}"#,
    );
    let mut cwd = sandbox.clone();
    run_console(
        &sandbox,
        &mut cwd,
        "$ pak why libnes\nerror: libnes isn't installed\nresolve: pak install\n[exit 1]\n$ pak why absent\nerror: absent is not a dependency of this project\nresolve: pak install absent\n[exit 1]\n$ pak why\nerror: pak why takes <pkg>\n[exit 1]\n$ pak why --all\nerror: pak why has no option --all\nresolve: pak why takes <pkg>\n[exit 1]\n$ pak why libnes extra\nerror: pak why has no option extra\nresolve: pak why takes <pkg>\n[exit 1]\n",
    );
    assert!(!sandbox.join("pak.lock").exists());
    assert!(!sandbox.join(".paks").exists());
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn accepted_conflicts_persist_for_candidates_add_update_and_remove() {
    let sandbox =
        std::env::temp_dir().join(format!("pak-accepted-conflicts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    for fixture in ["github-libnes", "github-libgfx-sprites"] {
        copy_folder(&stories_dir().join("fixtures").join(fixture), &sandbox);
    }
    pack_fake_repos(&sandbox);
    let manifest = br#"{
        "pak": 1,
        "description": "kept",
        "dependencies": {
            "libnes@0.1": { "pak": "github:manybyte/libnes@0.1", "profile": "unrom" },
            "libnes@0.2": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
            "sprites": { "pak": "github:manybyte/sprites@0.3" }
        },
        "use": ["libnes@0.2"],
        "allowConflicts": ["@other/kept"]
    }"#;
    write_file(&sandbox.join(".pak.json"), manifest);
    let (status, output) = shell(&sandbox, &sandbox, "pak install");
    assert_eq!(
        status, 1,
        "the unused candidate must also resolve: {output}"
    );
    assert_eq!(fs::read(sandbox.join(".pak.json")).unwrap(), manifest);
    assert!(!sandbox.join(".paks").exists());
    let (status, output) = shell(&sandbox, &sandbox, "pak install --allow-version-conflict");
    assert_eq!(
        status, 0,
        "accept the unused candidate's conflict: {output}"
    );
    assert!(output.contains("warning: in the build with libnes@0.1: sprites was built for @manybyte/libnes 0.2.1, using 0.1.4"), "{output}");
    let text = fs::read_to_string(sandbox.join(".pak.json")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        value["allowConflicts"],
        serde_json::json!(["@other/kept", "@manybyte/libnes"])
    );
    assert_eq!(value["description"], "kept");
    assert_eq!(value["use"], serde_json::json!(["libnes@0.2"]));
    assert!(sandbox.join(".paks/@manybyte/libnes@0.1.4").is_dir());
    assert!(sandbox.join(".paks/@manybyte/libnes@0.2.1").is_dir());
    assert_eq!(
        fs::canonicalize(sandbox.join(".paks/@manybyte/libnes")).unwrap(),
        fs::canonicalize(sandbox.join(".paks/@manybyte/libnes@0.2.1/inc")).unwrap()
    );
    for command in [
        "pak install",
        "pak install --allow-version-conflict",
        "pak update",
        "pak update sprites",
        "pak remove sprites",
        "pak install github:manybyte/libgfx@0.1 --allow-version-conflict",
    ] {
        let (status, output) = shell(&sandbox, &sandbox, command);
        assert_eq!(status, 0, "{command}: {output}");
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(sandbox.join(".pak.json")).unwrap()).unwrap();
        assert_eq!(
            value["allowConflicts"],
            serde_json::json!(["@other/kept", "@manybyte/libnes"])
        );
        if command != "pak remove sprites" {
            assert!(
                output.contains("was built for @manybyte/libnes"),
                "{command}: {output}"
            );
        }
        if command == "pak install --allow-version-conflict" {
            assert_eq!(fs::read_to_string(sandbox.join(".pak.json")).unwrap(), text);
            assert!(output.contains("up to date"), "{output}");
        }
    }
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn accepting_conflicts_does_not_guess_a_project_pick_or_save_a_failed_install() {
    let sandbox =
        std::env::temp_dir().join(format!("pak-rejected-conflicts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    for fixture in ["github-libnes", "github-libgfx-sprites"] {
        copy_folder(&stories_dir().join("fixtures").join(fixture), &sandbox);
    }
    pack_fake_repos(&sandbox);
    for manifest in [
        r#"{"pak":1,"dependencies":{"gfx":"github:manybyte/libgfx@0.1","sprites":"github:manybyte/sprites@0.3"}}"#,
        r#"{"pak":1,"dependencies":{"libnes":{"pak":"github:manybyte/libnes@0.2","profile":"unrom"},"gfx":"github:manybyte/libgfx@0.1","sprites":"github:manybyte/sprites@0.3","missing":{"path":"../absent"}}}"#,
    ] {
        write_file(&sandbox.join(".pak.json"), manifest.as_bytes());
        let (status, output) = shell(&sandbox, &sandbox, "pak install --allow-version-conflict");
        assert_eq!(status, 1, "{output}");
        assert!(
            !output.contains("has no option"),
            "the conflict flag must be recognized: {output}"
        );
        assert_eq!(
            fs::read(sandbox.join(".pak.json")).unwrap(),
            manifest.as_bytes()
        );
        assert!(!sandbox.join("pak.lock").exists());
        assert!(!sandbox.join(".paks").exists());
    }
    write_file(&sandbox.join(".pak.json"), b"{\"pak\":1}\n");
    let (status, output) = shell(&sandbox, &sandbox, "pak install --allow-version-conflict");
    assert_eq!(status, 0, "{output}");
    assert_eq!(
        fs::read(sandbox.join(".pak.json")).unwrap(),
        b"{\"pak\":1}\n"
    );
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn install_fsnames_warns_for_each_name_and_keeps_other_threats_out() {
    let sandbox = std::env::temp_dir().join(format!("pak-install-fsnames-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).unwrap();
    let manifest = br#"{"pak":1}"#;
    write_file(&sandbox.join(".pak.json"), manifest);
    let entries = vec![
        (
            ".pak.json".to_owned(),
            r#"{"pak":1,"name":"@acme/names","version":"1.0.0","files":["src"]}"#.to_owned(),
        ),
        ("src/Code.s".to_owned(), "first".to_owned()),
        ("src/code.s".to_owned(), "last".to_owned()),
        ("src/nul.h".to_owned(), "device".to_owned()),
    ];
    write_zip(&sandbox.join("names.pak"), &entries);
    let (status, output) = shell(&sandbox, &sandbox, "pak install ./names.pak");
    assert_eq!(status, 1, "{output}");
    assert!(
        output.contains("resolve: pak install ./names.pak --allow-fsnames"),
        "{output}"
    );
    assert_eq!(fs::read(sandbox.join(".pak.json")).unwrap(), manifest);
    assert!(!sandbox.join("pak.lock").exists());
    assert!(!sandbox.join(".paks").exists());

    for threat in ["../outside", ".git/hooks/pre-commit"] {
        let mut hostile = entries.clone();
        hostile.push((threat.to_owned(), "evil".to_owned()));
        write_zip(&sandbox.join("hostile.pak"), &hostile);
        let (status, output) = shell(
            &sandbox,
            &sandbox,
            "pak install ./hostile.pak --allow-fsnames",
        );
        assert_eq!(status, 1, "{output}");
        assert!(output.contains("is damaged or unsafe"), "{output}");
        assert!(!output.contains("warning:"), "{output}");
        assert_eq!(fs::read(sandbox.join(".pak.json")).unwrap(), manifest);
        assert!(!sandbox.join("pak.lock").exists());
        assert!(!sandbox.join(".paks").exists());
    }

    let (status, output) = shell(
        &sandbox,
        &sandbox,
        "pak install ./names.pak --allow-fsnames",
    );
    assert_eq!(status, 0, "{output}");
    assert_eq!(output.matches("warning:").count(), 2, "{output}");
    assert!(
        output.contains("src/Code.s and src/code.s would be one file on macOS or Windows"),
        "{output}"
    );
    assert!(
        output.contains("src/nul.h uses a name Windows keeps for a device"),
        "{output}"
    );
    assert_eq!(
        fs::read(sandbox.join(".paks/@acme/names@1.0.0/src/code.s")).unwrap(),
        b"last"
    );
    let (status, output) = shell(&sandbox, &sandbox, "pak install --locked --allow-fsnames");
    assert_eq!(status, 0, "{output}");
    assert!(output.contains("up to date"), "{output}");
    assert_eq!(output.matches("warning:").count(), 2, "{output}");
    let _ = fs::remove_dir_all(sandbox);
}

#[test]
fn every_story_file_has_a_test() {
    let on_disk: BTreeSet<String> = fs::read_dir(stories_dir())
        .expect("tests/stories exists")
        .map(|entry| {
            entry
                .expect("readable entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|name| name.strip_suffix(".md").map(str::to_owned))
        .filter(|name| name != "README")
        .collect();
    let listed: BTreeSet<String> = FILES.iter().map(|&name| name.to_owned()).collect();
    assert_eq!(on_disk, listed, "each story file needs a line in stories!");
}

fn stories_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stories")
}

/// One fenced block of a story, in the order it appears.
enum Block {
    Given {
        path: String,
        text: String,
    },
    GivenZip {
        path: String,
        entries: Vec<(String, String)>,
    },
    Expect {
        path: String,
        text: String,
    },
    Tree {
        folder: String,
        files: Vec<String>,
    },
    Console(String),
}

fn run(name: &str) {
    let text = fs::read_to_string(stories_dir().join(format!("{name}.md"))).expect("story exists");
    let sandbox = std::env::temp_dir().join(format!("pak-story-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    fs::create_dir_all(&sandbox).expect("sandbox created");

    let packs_fixtures = !text.contains("<!-- no-pack -->");
    for line in text.lines() {
        if let Some(fixture) = line
            .strip_prefix("<!-- fixture: ")
            .and_then(|rest| rest.strip_suffix(" -->"))
        {
            let (fixture, folder) = fixture.split_once(" in ").unwrap_or((fixture, ""));
            copy_folder(
                &stories_dir().join("fixtures").join(fixture),
                &sandbox.join(folder),
            );
        }
    }

    let mut cwd = sandbox.clone();
    for block in parse(&text) {
        match block {
            Block::Given { path, text } => write_file(&sandbox.join(path), text.as_bytes()),
            Block::GivenZip { path, entries } => write_zip(&sandbox.join(path), &entries),
            Block::Expect { path, text } => expect_file(&sandbox, &path, &text),
            Block::Tree { folder, files } => expect_tree(&sandbox, &folder, &files),
            Block::Console(session) => {
                if packs_fixtures {
                    pack_fake_repos(&sandbox);
                }
                run_console(&sandbox, &mut cwd, &session);
            }
        }
    }
    let _ = fs::remove_dir_all(&sandbox);
}

fn parse(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some(info) = line.strip_prefix("```") else {
            continue;
        };
        let mut body = String::new();
        for inner in lines.by_ref() {
            if inner == "```" {
                break;
            }
            body.push_str(inner);
            body.push('\n');
        }
        let words: Vec<&str> = info.split_whitespace().collect();
        let block = match words.as_slice() {
            ["console"] => Block::Console(body),
            [_, "given", path] => Block::Given {
                path: (*path).to_owned(),
                text: body,
            },
            [_, "given-zip", path] => Block::GivenZip {
                path: (*path).to_owned(),
                entries: body
                    .lines()
                    .map(|entry| {
                        let (name, content) = entry
                            .split_once(" => ")
                            .expect("zip entry is `name => content`");
                        (name.to_owned(), content.replace("\\n", "\n"))
                    })
                    .collect(),
            },
            [_, "expect", path] => Block::Expect {
                path: (*path).to_owned(),
                text: body,
            },
            [_, "tree", folder] => Block::Tree {
                folder: (*folder).to_owned(),
                files: body
                    .lines()
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
            },
            _ => continue,
        };
        blocks.push(block);
    }
    blocks
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("fixture folder created");
    for entry in fs::read_dir(from).unwrap_or_else(|_| panic!("fixture {} exists", from.display()))
    {
        let entry = entry.expect("readable entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            fs::create_dir_all(&target).expect("folder created");
            copy_folder(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("fixture file copied");
        }
    }
}

fn write_file(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().expect("file has a folder")).expect("folder created");
    fs::write(path, bytes).expect("file written");
}

fn write_zip(path: &Path, entries: &[(String, String)]) {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, content) in entries {
        zip.start_file(name.as_str(), options)
            .expect("zip entry started");
        zip.write_all(content.as_bytes())
            .expect("zip entry written");
    }
    write_file(path, &zip.finish().expect("zip finished").into_inner());
}

/// Builds `<name>.pak` in each commit folder of the fake GitHub, as the repo's author would have
/// before pushing. A commit folder that already holds a `.pak` file is left as it is.
fn pack_fake_repos(sandbox: &Path) {
    let github = sandbox.join("github");
    for commit in folders_at_depth(&github, 3) {
        let has_manifest = commit.join(".pak.json").is_file();
        let has_pak = fs::read_dir(&commit)
            .expect("commit folder readable")
            .any(|entry| {
                entry
                    .expect("readable entry")
                    .path()
                    .extension()
                    .is_some_and(|ext| ext == "pak")
            });
        if has_manifest && !has_pak {
            let (status, output) = shell(sandbox, &commit, "pak it");
            assert!(
                status == 0,
                "packing fake repo {} failed:\n{output}",
                commit.display()
            );
        }
    }
}

fn folders_at_depth(folder: &Path, depth: usize) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let children = entries
        .map(|entry| entry.expect("readable entry").path())
        .filter(|path| path.is_dir());
    if depth == 1 {
        children.collect()
    } else {
        children
            .flat_map(|child| folders_at_depth(&child, depth - 1))
            .collect()
    }
}

fn shell(sandbox: &Path, cwd: &Path, command: &str) -> (i32, String) {
    #[cfg(windows)]
    if let Some(path) = command.strip_prefix("readlink ") {
        let link = cwd.join(path);
        let target = fs::read_link(&link).expect("link readable");
        let relative = link_target_for_story(&link, &target);
        return (
            0,
            format!("{}\n", relative.display().to_string().replace('\\', "/")),
        );
    }
    let pak = Path::new(env!("CARGO_BIN_EXE_pak"));
    let path = format!(
        "{}:{}",
        pak.parent().expect("pak has a folder").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let home = sandbox.join(".home");
    fs::create_dir_all(&home).expect("home created");
    let output = Command::new("sh")
        .arg("-c")
        .arg(format!("exec 2>&1; {command}"))
        .current_dir(cwd)
        .env("PATH", path)
        .env("HOME", &home)
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("PAK_TEST_GITHUB", sandbox.join("github"))
        .env("NO_COLOR", "1")
        .env("LC_ALL", "C")
        .env("MSYS", "winsymlinks:nativestrict")
        .output()
        .expect("sh runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

#[cfg(any(windows, test))]
fn link_target_for_story(link: &Path, target: &Path) -> PathBuf {
    if target.is_absolute() {
        if let (Ok(parent), Ok(target)) = (
            fs::canonicalize(link.parent().unwrap()),
            fs::canonicalize(target),
        ) {
            if let Ok(relative) = target.strip_prefix(parent) {
                return relative.to_path_buf();
            }
        }
    }
    target.to_path_buf()
}

#[test]
fn absolute_link_target_is_relative_to_the_resolved_parent() {
    let root = std::env::temp_dir().join(format!("pak-link-target-{}", std::process::id()));
    let parent = root.join("project/.paks/@manybyte");
    fs::create_dir_all(parent.join("libnes@0.2.1/inc")).unwrap();
    fs::create_dir_all(root.join("old")).unwrap();
    let link = root.join("old/../project/.paks/@manybyte/libnes");
    let target = parent.join("libnes@0.2.1/inc");
    assert_eq!(
        link_target_for_story(&link, &target),
        PathBuf::from("libnes@0.2.1/inc")
    );
    assert_eq!(
        link_target_for_story(&link, &root.join("old")),
        root.join("old")
    );
    fs::remove_dir_all(root).unwrap();
}

fn run_console(sandbox: &Path, cwd: &mut PathBuf, session: &str) {
    let mut steps: Vec<(String, Vec<String>)> = Vec::new();
    for line in session.lines() {
        if let Some(command) = line.strip_prefix("$ ") {
            steps.push((command.to_owned(), Vec::new()));
        } else if let Some((_, expected)) = steps.last_mut() {
            expected.push(line.to_owned());
        }
    }
    for (command, mut expected) in steps {
        if let Some(folder) = command.strip_prefix("cd ") {
            *cwd = cwd.join(folder);
            continue;
        }
        let mut expected_status = 0;
        if let Some(code) = expected
            .last()
            .and_then(|last| last.strip_prefix("[exit "))
            .and_then(|rest| rest.strip_suffix(']'))
        {
            expected_status = code.parse().expect("exit code is a number");
            expected.pop();
        }
        let (status, output) = shell(sandbox, cwd, &command);
        let actual: Vec<&str> = output.lines().collect();
        let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
        assert!(
            status == expected_status && lines_match(&expected, &actual),
            "\n$ {command}\n--- expected (exit {expected_status})\n{}\n--- got (exit {status})\n{output}",
            expected.join("\n"),
        );
    }
}

fn expect_file(sandbox: &Path, path: &str, expected: &str) {
    let actual = fs::read_to_string(sandbox.join(path)).unwrap_or_else(|_| panic!("{path} exists"));
    let is_json = Path::new(path)
        .extension()
        .is_some_and(|ext| ext == "json" || ext == "lock");
    let matches = if is_json {
        let expected: serde_json::Value =
            serde_json::from_str(expected).expect("expected JSON parses");
        serde_json::from_str(&actual).is_ok_and(|actual| json_matches(&expected, &actual))
    } else {
        let expected: Vec<&str> = expected.lines().collect();
        lines_match(&expected, &actual.lines().collect::<Vec<_>>())
    };
    assert!(
        matches,
        "\n{path}\n--- expected\n{expected}--- got\n{actual}"
    );
}

fn expect_tree(sandbox: &Path, folder: &str, expected: &[String]) {
    let mut actual = Vec::new();
    list_files(sandbox, &sandbox.join(folder), &mut actual);
    actual.sort();
    assert!(
        actual == expected,
        "\nfiles under {folder}\n--- expected\n{}\n--- got\n{}",
        expected.join("\n"),
        actual.join("\n"),
    );
}

fn list_files(sandbox: &Path, folder: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("readable entry").path();
        let is_link = path
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink());
        if path.is_dir() && !is_link {
            list_files(sandbox, &path, files);
        } else {
            let relative = path.strip_prefix(sandbox).expect("inside sandbox");
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// Compares JSON by value, so key order and spacing are free; a string may use `[..]`.
fn json_matches(expected: &serde_json::Value, actual: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (expected, actual) {
        (Value::String(expected), Value::String(actual)) => line_matches(expected, actual),
        (Value::Array(expected), Value::Array(actual)) => {
            expected.len() == actual.len()
                && expected.iter().zip(actual).all(|(e, a)| json_matches(e, a))
        }
        (Value::Object(expected), Value::Object(actual)) => {
            expected.len() == actual.len()
                && expected
                    .iter()
                    .all(|(key, e)| actual.get(key).is_some_and(|a| json_matches(e, a)))
        }
        _ => expected == actual,
    }
}

/// Matches output line by line; a line `...` stands for any number of lines.
fn lines_match(expected: &[&str], actual: &[&str]) -> bool {
    match expected.split_first() {
        None => actual.is_empty(),
        Some((&"...", rest)) => (0..=actual.len()).any(|skip| lines_match(rest, &actual[skip..])),
        Some((first, rest)) => actual
            .split_first()
            .is_some_and(|(line, others)| line_matches(first, line) && lines_match(rest, others)),
    }
}

/// Matches one line; `[..]` stands for any text within it.
fn line_matches(expected: &str, actual: &str) -> bool {
    let parts: Vec<&str> = expected.split("[..]").collect();
    if parts.len() == 1 {
        return expected == actual;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    let Some(mut rest) = actual.strip_prefix(first) else {
        return false;
    };
    for middle in &parts[1..parts.len() - 1] {
        let Some(at) = rest.find(middle) else {
            return false;
        };
        rest = &rest[at + middle.len()..];
    }
    rest.len() >= last.len() && rest.ends_with(last)
}
