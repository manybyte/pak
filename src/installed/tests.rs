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
use std::path::{Path, PathBuf};

use pak_core::install::Unpacked;
use pak_core::pack::{self, ArchivePath, Cksum};

use super::{Error, cksum, room_for, write, write_files};
use crate::save::{self, FolderError};

/// An empty folder of the test's own, so tests running at once never share one.
fn sandbox(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pak-installed-{test}-{}", std::process::id()));
    // A folder a killed run left behind; none is the usual case.
    save::remove_folder(&folder).expect("an old sandbox removed");
    fs::create_dir_all(&folder).expect("sandbox created");
    folder
}

fn file(path: &str, bytes: &[u8]) -> Unpacked {
    Unpacked {
        path: ArchivePath::parse(path).expect("test path is valid"),
        bytes: bytes.to_vec(),
    }
}

fn libnes() -> Vec<Unpacked> {
    vec![
        file(".pak.json", br#"{"pak":1}"#),
        file("include/nes/sys.h", b"int x;\n"),
        file("lib/libnes.lib", b"\x00\x01\x02"),
    ]
}

/// What the `.pak` of `files` records as its checksum.
fn packed_cksum(files: &[Unpacked]) -> Cksum {
    let borrowed: Vec<(&ArchivePath, &[u8])> = files
        .iter()
        .map(|file| (&file.path, file.bytes.as_slice()))
        .collect();
    pack::write(&borrowed).expect("archive written").cksum
}

/// Every file under `folder`, by its path inside it, sorted.
fn listed(folder: &Path) -> Vec<String> {
    let mut paths = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(&next).expect("folder lists") {
            let path = entry.expect("entry lists").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let inside = path.strip_prefix(folder).expect("path is inside");
                paths.push(inside.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    paths.sort();
    paths
}

/// Lets the test change an installed file or folder, as a person would after `chmod u+w`.
fn writable(path: &Path) {
    let mut permissions = fs::metadata(path).expect("path exists").permissions();
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "the test edits an installed package on purpose"
    )]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions).expect("path made writable");
}

#[test]
fn write_puts_each_file_at_its_archive_path_read_only() {
    let folder = sandbox("paths").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("package written");

    assert_eq!(
        listed(&folder),
        [".pak.json", "include/nes/sys.h", "lib/libnes.lib"]
    );
    assert_eq!(
        fs::read(folder.join("include/nes/sys.h")).expect("file reads"),
        b"int x;\n"
    );
    for path in [".pak.json", "include/nes/sys.h", "lib/libnes.lib"] {
        let permissions = fs::metadata(folder.join(path))
            .expect("file exists")
            .permissions();
        assert!(permissions.readonly(), "{path} is read-only");
    }
}

#[test]
fn write_over_an_older_install_leaves_only_the_new_files() {
    let folder = sandbox("replace").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("first version written");
    let newer = vec![
        file(".pak.json", br#"{"pak":1,"version":"0.2.0"}"#),
        file("include/nes/ppu.h", b"int ppu;\n"),
    ];
    write(&folder, &newer).expect("second version written");

    assert_eq!(listed(&folder), [".pak.json", "include/nes/ppu.h"]);
    assert_eq!(
        listed(folder.parent().expect("owner folder")),
        ["libnes@0.2.1/.pak.json", "libnes@0.2.1/include/nes/ppu.h"]
    );
}

#[test]
fn write_that_fails_leaves_the_older_install_in_place() {
    let folder = sandbox("failed").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("first version written");
    // `lib` can't be both a file and a folder, so the second file can't be written.
    let broken = vec![file("lib", b"file\n"), file("lib/libnes.lib", b"\x03")];

    assert!(write(&folder, &broken).is_err());
    assert_eq!(
        listed(folder.parent().expect("owner folder")),
        [
            "libnes@0.2.1/.pak.json",
            "libnes@0.2.1/include/nes/sys.h",
            "libnes@0.2.1/lib/libnes.lib"
        ]
    );
}

#[test]
fn cksum_of_an_installed_folder_is_the_packages_checksum() {
    let folder = sandbox("cksum").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("package written");

    assert_eq!(
        cksum(&folder).expect("folder read"),
        packed_cksum(&libnes())
    );
}

#[test]
fn cksum_changes_when_a_file_is_edited_added_or_removed() {
    let root = sandbox("changed");
    let expected = packed_cksum(&libnes());
    let edited = root.join("edited");
    write(&edited, &libnes()).expect("package written");
    writable(&edited.join("include/nes/sys.h"));
    fs::write(edited.join("include/nes/sys.h"), b"int y;\n").expect("file edited");
    let added = root.join("added");
    write(&added, &libnes()).expect("package written");
    fs::write(added.join("include/nes/extra.h"), b"\n").expect("file added");
    let removed = root.join("removed");
    write(&removed, &libnes()).expect("package written");
    fs::remove_file(removed.join("lib/libnes.lib")).expect("file removed");

    for folder in [edited, added, removed] {
        assert_ne!(cksum(&folder).expect("folder read"), expected);
    }
}

#[cfg(unix)]
#[test]
fn cksum_reports_a_link_inside_without_following_it() {
    let folder = sandbox("link").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("package written");
    std::os::unix::fs::symlink("/etc/hosts", folder.join("include/hosts.h")).expect("link made");

    match cksum(&folder) {
        Err(Error::NotInstalled { path }) => {
            assert_eq!(path, folder.join("include/hosts.h"));
        }
        other => panic!("expected the link reported, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn cksum_reports_a_package_folder_that_is_a_link() {
    let root = sandbox("folder-link");
    let real = root.join("real");
    write(&real, &libnes()).expect("package written");
    let folder = root.join(".paks/@manybyte/libnes@0.2.1");
    fs::create_dir_all(folder.parent().expect("owner folder")).expect("owner folder made");
    std::os::unix::fs::symlink(&real, &folder).expect("link made");

    match cksum(&folder) {
        Err(Error::NotInstalled { path }) => assert_eq!(path, folder),
        other => panic!("expected the link reported, got {other:?}"),
    }
}

#[test]
fn room_for_more_than_the_disk_holds_is_refused() {
    let folder = sandbox("no-room").join(".paks/@manybyte/libnes@0.2.1");

    match room_for(&folder, [u64::MAX].into_iter()) {
        Err(Error::NoRoom { path, needed, free }) => {
            assert_eq!(path, folder);
            assert_eq!(needed, u64::MAX);
            assert!(free < needed);
        }
        other => panic!("expected no room, got {other:?}"),
    }
    room_for(&folder, [1].into_iter()).expect("one byte fits");
}

/// A folder on a small disk, named by `PAK_SMALL_DISK`, e.g. a RAM disk of a few MB.
fn small_disk(test: &str) -> PathBuf {
    let disk =
        std::env::var_os("PAK_SMALL_DISK").expect("PAK_SMALL_DISK names a folder on a small disk");
    let folder = Path::new(&disk).join(format!("pak-installed-{test}-{}", std::process::id()));
    save::remove_folder(&folder).expect("an old folder removed");
    fs::create_dir_all(&folder).expect("folder made on the small disk");
    folder
}

/// A package with one file twice the size of the free space on the disk at `folder`.
fn too_big_for(folder: &Path) -> Vec<Unpacked> {
    let free = fs4::available_space(folder).expect("free space read");
    let size = usize::try_from(free * 2).expect("fits in memory");
    vec![
        file(".pak.json", br#"{"pak":1}"#),
        file("lib/big.lib", &vec![7; size]),
    ]
}

/// The first version, as `libnes()` writes it, is all the owner folder holds.
fn only_the_older_install(folder: &Path) {
    assert_eq!(
        listed(folder.parent().expect("owner folder")),
        [
            "libnes@0.2.1/.pak.json",
            "libnes@0.2.1/include/nes/sys.h",
            "libnes@0.2.1/lib/libnes.lib"
        ]
    );
}

#[test]
#[ignore = "needs a small disk: set PAK_SMALL_DISK"]
fn write_onto_a_disk_without_room_is_refused_and_keeps_the_older_install() {
    let root = small_disk("refused");
    let folder = root.join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("first version written");

    assert!(matches!(
        write(&folder, &too_big_for(&root)),
        Err(Error::NoRoom { .. })
    ));
    only_the_older_install(&folder);
    let _ = save::remove_folder(&root);
}

#[test]
#[ignore = "needs a small disk: set PAK_SMALL_DISK"]
fn disk_filling_up_during_a_write_keeps_the_older_install() {
    let root = small_disk("filled");
    let folder = root.join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("first version written");
    let big = too_big_for(&root);

    // Past the space check, as when another program fills the disk meanwhile.
    match save::whole_folder(&folder, |partial| write_files(partial, &big)) {
        Err(FolderError::Filling(Error::Io { source, .. })) => {
            assert_eq!(source.kind(), std::io::ErrorKind::StorageFull);
        }
        other => panic!("expected the disk full, got {other:?}"),
    }
    only_the_older_install(&folder);
    let _ = save::remove_folder(&root);
}

#[test]
fn write_that_fails_after_a_crash_between_the_renames_keeps_the_older_install() {
    let folder = sandbox("crashed").join(".paks/@manybyte/libnes@0.2.1");
    write(&folder, &libnes()).expect("first version written");
    // A run killed after moving the older install aside, before renaming the new one in.
    fs::rename(&folder, folder.with_file_name(".libnes@0.2.1.old")).expect("moved aside");
    let broken = vec![file("lib", b"file\n"), file("lib/libnes.lib", b"\x03")];

    assert!(write(&folder, &broken).is_err());
    assert_eq!(
        listed(folder.parent().expect("owner folder")),
        [
            "libnes@0.2.1/.pak.json",
            "libnes@0.2.1/include/nes/sys.h",
            "libnes@0.2.1/lib/libnes.lib"
        ]
    );
}
