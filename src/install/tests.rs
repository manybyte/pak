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

use super::install_again;

fn hint(key: &str, version: Option<&str>) -> Option<String> {
    let version = version.map(|text| semver::VersionReq::parse(text).unwrap());
    install_again(key, version.as_ref()).map(|message| message.to_string())
}

#[test]
fn a_missing_package_is_installed_again_with_a_version_a_person_would_type() {
    let install = |text: &str| Some(text.to_owned());
    assert_eq!(
        hint("@manybyte/libnes", Some("0.2")),
        install("pak install @manybyte/libnes@0.2")
    );
    assert_eq!(
        hint("@manybyte/libnes", Some("0.2.1")),
        install("pak install @manybyte/libnes@0.2.1")
    );
    assert_eq!(
        hint("@manybyte/libnes", None),
        install("pak install @manybyte/libnes")
    );
}

#[test]
fn a_missing_package_with_a_range_is_installed_again_without_one() {
    for range in [">=0.2, <0.3", "~0.2", "=0.2.1", "*", ">0.2"] {
        assert_eq!(
            hint("@manybyte/libnes", Some(range)),
            Some("pak install @manybyte/libnes".to_owned()),
            "{range}"
        );
    }
}

#[test]
fn a_missing_dependency_under_another_key_gets_no_install_line() {
    assert_eq!(hint("libnes", Some("0.2")), None);
}

#[cfg(unix)]
#[test]
fn install_rebuilds_the_short_view() {
    use std::fs;
    let root = std::env::temp_dir().join(format!("pak-old-includes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let short = root.join(".paks/.short");
    fs::create_dir_all(short.join("nes")).unwrap();
    fs::write(short.join("nes/sys.inc"), b"old stub").unwrap();
    fs::write(root.join(".pak.json"), br#"{"pak":1}"#).unwrap();

    super::run(&root, super::Options::default()).unwrap();
    assert!(short.is_dir());
    assert!(!short.join("nes/sys.inc").exists());
    assert!(root.join(".pak.json").is_file());
    super::run(&root, super::Options::default()).unwrap();
    assert_eq!(fs::read_dir(&short).unwrap().count(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_folder_install_allows_device_names_only_with_the_flag_and_warns() {
    let root = std::env::temp_dir().join(format!("pak-folder-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("source")).unwrap();
    std::fs::write(
        root.join("source/.pak.json"),
        br#"{"pak":1,"name":"@acme/names","version":"1.0.0","files":["nul.h"]}"#,
    )
    .unwrap();
    std::fs::write(root.join("source/nul.h"), b"header").unwrap();
    let source = pak_core::paks::Location::Folder(
        pak_core::manifest::DependencyPath::parse("./source").unwrap(),
    );
    assert!(super::read_local_with_names(&root, &source, None, false).is_err());
    let (package, warnings) =
        super::read_local_with_names(&root, &source, None, true).expect("names permitted");
    assert_eq!(package.name.to_string(), "@acme/names");
    assert_eq!(
        warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["nul.h uses a name Windows keeps for a device"]
    );
    assert_eq!(
        package
            .files
            .iter()
            .find(|file| file.path.as_str() == "nul.h")
            .unwrap()
            .bytes,
        b"header"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_failed_install_transaction_restores_files_links_permissions_and_absence() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use pak_core::message::{Id, Message};

    use crate::{output::Failure, save};

    let root = std::env::temp_dir().join(format!("pak-transaction-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".paks/unknown")).unwrap();
    std::fs::create_dir(root.join("outside")).unwrap();
    std::fs::write(root.join("outside/kept"), b"outside").unwrap();
    std::fs::write(root.join(".paks/unknown/kept"), b"old install").unwrap();
    std::fs::set_permissions(
        root.join(".paks/unknown/kept"),
        std::fs::Permissions::from_mode(0o440),
    )
    .unwrap();
    symlink("../outside", root.join(".paks/link")).unwrap();
    symlink("missing", root.join(".paks/dangling")).unwrap();
    std::fs::write(root.join(".pak.json"), b"original manifest").unwrap();

    let error = save::transaction(&root, &[".paks", ".pak.json", "pak.lock"], || {
        save::remove_folder(&root.join(".paks")).unwrap();
        std::fs::create_dir(root.join(".paks")).unwrap();
        std::fs::write(root.join(".paks/new"), b"new install").unwrap();
        save::whole(&root.join(".pak.json"), b"changed manifest").unwrap();
        save::whole(&root.join("pak.lock"), b"new lock").unwrap();
        Err::<(), _>(Failure::new(Message::new(Id::UpToDate)))
    })
    .unwrap_err();

    assert_eq!(error.errors(), [Message::new(Id::UpToDate)]);
    assert_eq!(
        std::fs::read(root.join(".paks/unknown/kept")).unwrap(),
        b"old install"
    );
    assert_eq!(
        std::fs::metadata(root.join(".paks/unknown/kept"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o440
    );
    assert_eq!(
        std::fs::read_link(root.join(".paks/link")).unwrap(),
        std::path::Path::new("../outside")
    );
    assert_eq!(
        std::fs::read_link(root.join(".paks/dangling")).unwrap(),
        std::path::Path::new("missing")
    );
    assert_eq!(
        std::fs::read(root.join("outside/kept")).unwrap(),
        b"outside"
    );
    assert_eq!(
        std::fs::read(root.join(".pak.json")).unwrap(),
        b"original manifest"
    );
    assert!(!root.join("pak.lock").exists());
    assert!(!root.join(".paks/new").exists());
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 3);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_failed_add_save_restores_the_project_and_prior_installation() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    for installed in [false, true] {
        let root = std::env::temp_dir().join(format!(
            "pak-add-save-failure-{}-{installed}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("source")).unwrap();
        fs::write(root.join(".pak.json"), b"{\"pak\":1}\n").unwrap();
        let source = |version, bytes: &[u8]| {
            fs::write(
                root.join("source/.pak.json"),
                format!(
                    r#"{{"pak":1,"name":"@acme/saved","version":"{version}","files":["include/saved.h"]}}"#
                ),
            )
            .unwrap();
            fs::create_dir_all(root.join("source/include")).unwrap();
            fs::write(root.join("source/include/saved.h"), bytes).unwrap();
        };
        source("1.0.0", b"old code");
        if installed {
            super::add(&root, &["./source"], None, super::Options::default()).unwrap();
        }
        let manifest = fs::read(root.join(".pak.json")).unwrap();
        let lock = installed.then(|| fs::read(root.join("pak.lock")).unwrap());
        let layout = || {
            let mut entries = std::collections::BTreeSet::new();
            let mut folders = vec![root.join(".paks")];
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(folder).unwrap() {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    let kind = entry.file_type().unwrap();
                    if kind.is_dir() {
                        folders.push(path.clone());
                    }
                    entries.insert((
                        path.strip_prefix(&root).unwrap().to_path_buf(),
                        kind.is_dir(),
                        kind.is_symlink().then(|| fs::read_link(&path).unwrap()),
                    ));
                }
            }
            entries
        };
        let prior_layout = installed.then(layout);
        let old_file = root.join(".paks/@acme/saved@1.0.0/include/saved.h");
        let permissions = installed.then(|| fs::metadata(&old_file).unwrap().permissions().mode());
        source("2.0.0", b"new code");
        // A directory at the partial filename makes the final lock save fail after other writes.
        fs::create_dir(root.join(".pak.lock.partial")).unwrap();
        let error = super::add(&root, &["./source"], None, super::Options::default())
            .expect_err("the lockfile save must fail");
        assert!(
            error
                .errors()
                .iter()
                .any(|message| message.to_string().contains("pak.lock")),
            "{error:?}"
        );
        assert_eq!(fs::read(root.join(".pak.json")).unwrap(), manifest);
        if installed {
            assert_eq!(fs::read(root.join("pak.lock")).unwrap(), lock.unwrap());
            assert_eq!(layout(), prior_layout.unwrap());
            assert_eq!(fs::read(&old_file).unwrap(), b"old code");
            assert_eq!(
                fs::metadata(&old_file).unwrap().permissions().mode(),
                permissions.unwrap()
            );
        } else {
            assert!(!root.join("pak.lock").exists());
            assert!(!root.join(".paks").exists());
        }
        assert!(!root.join(".paks/@acme/saved@2.0.0").exists());
        assert!(!fs::read_dir(&root).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".pak-transaction-")
        }));
        fs::remove_dir_all(root).unwrap();
    }
}
