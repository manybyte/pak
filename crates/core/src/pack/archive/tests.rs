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

use std::io::{Cursor, Read};

use crate::manifest::PathError;

use sha2::{Digest, Sha256};

use super::{ArchivePath, SharedPath, WriteError, cksum, write};

fn path(text: &str) -> ArchivePath {
    ArchivePath::parse(text).expect("test path is valid")
}

fn libnes() -> Vec<(ArchivePath, Vec<u8>)> {
    vec![
        (path("include/sys.h"), b"int x;\n".to_vec()),
        (path(".pak.json"), br#"{"pak":1}"#.to_vec()),
    ]
}

fn borrowed(files: &[(ArchivePath, Vec<u8>)]) -> Vec<(&ArchivePath, &[u8])> {
    files
        .iter()
        .map(|(path, bytes)| (path, bytes.as_slice()))
        .collect()
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("archive reads back");
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).expect("entry reads back");
            let mut contents = Vec::new();
            file.read_to_end(&mut contents)
                .expect("entry contents read");
            (file.name().to_owned(), contents)
        })
        .collect()
}

#[test]
fn write_puts_every_file_at_its_path_in_path_order() {
    let files = vec![
        (path("include/nes/sys.h"), b"h".to_vec()),
        (path("inc/nes/sys.inc"), b"inc".to_vec()),
        (path("README.md"), b"readme".to_vec()),
        (path(".pak.json"), b"{}".to_vec()),
        (path("LICENSE"), b"MIT".to_vec()),
    ];
    let archive = write(&borrowed(&files)).expect("archive written");
    assert_eq!(
        entries(&archive.bytes),
        vec![
            (".pak.json".to_owned(), b"{}".to_vec()),
            ("LICENSE".to_owned(), b"MIT".to_vec()),
            ("README.md".to_owned(), b"readme".to_vec()),
            ("inc/nes/sys.inc".to_owned(), b"inc".to_vec()),
            ("include/nes/sys.h".to_owned(), b"h".to_vec()),
        ]
    );
}

#[test]
fn write_gives_the_same_bytes_whatever_order_the_files_come_in() {
    let files = libnes();
    let mut reversed = libnes();
    reversed.reverse();
    let first = write(&borrowed(&files)).expect("archive written");
    let second = write(&borrowed(&reversed)).expect("archive written");
    assert_eq!(first.bytes, second.bytes);
}

#[test]
fn write_takes_nothing_from_the_clock_or_the_machine() {
    let archive = write(&borrowed(&libnes())).expect("archive written");
    let mut zip = zip::ZipArchive::new(Cursor::new(&archive.bytes)).expect("archive reads back");
    for index in 0..zip.len() {
        let file = zip.by_index(index).expect("entry reads back");
        assert_eq!(file.last_modified(), Some(zip::DateTime::DEFAULT));
        assert_eq!(file.unix_mode(), Some(0o100_644));
    }
    // Byte 5 of each central directory record names the host system; 3 is Unix.
    let hosts: Vec<u8> = archive
        .bytes
        .windows(6)
        .filter(|window| window.starts_with(b"PK\x01\x02"))
        .map(|window| window[5])
        .collect();
    assert_eq!(hosts, vec![3, 3]);
}

#[test]
fn write_sums_each_file_with_its_path_in_path_order() {
    let archive = write(&borrowed(&libnes())).expect("archive written");
    assert_eq!(
        archive.cksum.as_str(),
        "sha256:e7b15eb4de578cb26ec0770742453e3a0ebebc755b6007db1da991c0cd9bbd54"
    );
}

#[test]
fn cksum_is_the_same_for_files_in_any_order() {
    // `libnes` lists `include/sys.h` before `.pak.json`, out of path order.
    assert_eq!(
        cksum(&borrowed(&libnes())).as_str(),
        "sha256:e7b15eb4de578cb26ec0770742453e3a0ebebc755b6007db1da991c0cd9bbd54"
    );
}

#[test]
fn write_checksum_changes_with_a_path_or_a_byte() {
    let base = write(&borrowed(&libnes())).expect("archive written").cksum;
    let mut renamed = libnes();
    renamed[0].0 = path("include/sys2.h");
    let mut edited = libnes();
    edited[0].1 = b"int y;\n".to_vec();
    for files in [renamed, edited] {
        assert_ne!(
            write(&borrowed(&files)).expect("archive written").cksum,
            base
        );
    }
}

#[test]
fn write_fails_when_two_files_share_a_path() {
    let files = vec![
        (path("include/sys.h"), b"one".to_vec()),
        (path("include/sys.h"), b"two".to_vec()),
    ];
    let error = write(&borrowed(&files)).expect_err("duplicate path refused");
    assert!(matches!(
        &error,
        WriteError::Shared(paths) if paths.problems() == [SharedPath(path("include/sys.h"))]
    ));
    assert_eq!(error.to_string(), "pak couldn't build it");
}

#[test]
fn write_names_every_path_it_refuses() {
    let files = vec![
        (path("a"), b"1".to_vec()),
        (path("a"), b"2".to_vec()),
        (path("a"), b"3".to_vec()),
        (path("b"), b"4".to_vec()),
        (path("b"), b"5".to_vec()),
    ];
    let error = write(&borrowed(&files)).expect_err("shared paths refused");
    assert!(matches!(
        &error,
        WriteError::Shared(paths)
            if paths.problems() == [SharedPath(path("a")), SharedPath(path("b"))]
    ));
    assert_eq!(error.to_string(), "pak couldn't build it");
}

#[test]
fn archive_path_is_only_a_plain_file_path() {
    for text in [
        "./include/sys.h",
        "include/",
        "include//sys.h",
        "include/./sys.h",
        ".",
    ] {
        assert_eq!(ArchivePath::parse(text), Err(PathError::Untidy), "{text}");
    }
    assert_eq!(ArchivePath::parse(""), Err(PathError::Empty));
    assert_eq!(ArchivePath::parse("../x"), Err(PathError::Parent));
    assert_eq!(path("include/sys.h").as_str(), "include/sys.h");
}

#[test]
fn write_gives_the_bytes_committed_paks_rely_on() {
    // A change here changes every committed `.pak`; it needs a reason, not a new value.
    let archive = write(&borrowed(&libnes())).expect("archive written");
    assert_eq!(
        format!("{:x}", Sha256::digest(&archive.bytes)),
        "cdce7810d8cc34c11429551d18e7cf090b7e0cb08e8b230b35292cb389b37524"
    );
}
