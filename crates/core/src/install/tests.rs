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

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, System, ZipWriter};

use super::{Limits, Problem, ReadError, Unpacked, unpack, unpack_allowing_names};
use crate::manifest::PathError;
use crate::pack::{self, ArchivePath};

fn path(text: &str) -> ArchivePath {
    ArchivePath::parse(text).expect("test path is valid")
}

/// One entry of a zip `pak it` would never write.
enum Entry<'a> {
    File(&'a str, &'a [u8]),
    Folder(&'a str),
    Link(&'a str, &'a str),
}

fn zip(entries: &[Entry]) -> Vec<u8> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .system(System::Unix);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for entry in entries {
        match entry {
            Entry::File(name, bytes) => {
                zip.start_file(*name, options).expect("entry starts");
                zip.write_all(bytes).expect("entry written");
            }
            Entry::Folder(name) => zip.add_directory(*name, options).expect("folder added"),
            Entry::Link(name, target) => {
                zip.add_symlink(*name, *target, options)
                    .expect("link added");
            }
        }
    }
    zip.finish().expect("zip finishes").into_inner()
}

fn files(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let entries: Vec<Entry> = entries
        .iter()
        .map(|(name, bytes)| Entry::File(name, bytes))
        .collect();
    zip(&entries)
}

fn problems(pak: &[u8], limits: &Limits) -> Vec<Problem> {
    unpack(pak, limits)
        .expect_err("archive refused")
        .problems()
        .to_vec()
}

fn refused(pak: &[u8]) -> Vec<Problem> {
    problems(pak, &Limits::default())
}

/// Where each record of `signature` starts.
fn records(pak: &[u8], signature: [u8; 4]) -> Vec<usize> {
    pak.windows(4)
        .enumerate()
        .filter(|(_, window)| **window == signature)
        .map(|(start, _)| start)
        .collect()
}

fn set_u32(pak: &mut [u8], at: usize, value: u32) {
    pak[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn unpack_gives_every_file_sorted_by_path() {
    let readme = path("README.md");
    let header = path("include/nes/sys.h");
    let manifest = path(".pak.json");
    let archive = pack::write(&[
        (&readme, b"readme".as_slice()),
        (&header, b"int x;\n".as_slice()),
        (&manifest, b"{}".as_slice()),
    ])
    .expect("archive written");
    assert_eq!(
        unpack(&archive.bytes, &Limits::default()),
        Ok(vec![
            Unpacked {
                path: path(".pak.json"),
                bytes: b"{}".to_vec(),
            },
            Unpacked {
                path: path("README.md"),
                bytes: b"readme".to_vec(),
            },
            Unpacked {
                path: path("include/nes/sys.h"),
                bytes: b"int x;\n".to_vec(),
            },
        ])
    );
}

#[test]
fn unpack_skips_folder_entries_and_keeps_their_files() {
    let pak = zip(&[
        Entry::Folder("include/"),
        Entry::File("include/sys.h", b"h"),
    ]);
    assert_eq!(
        unpack(&pak, &Limits::default()),
        Ok(vec![Unpacked {
            path: path("include/sys.h"),
            bytes: b"h".to_vec(),
        }])
    );
}

#[test]
fn unpack_refuses_entries_that_leave_the_package_folder() {
    for name in [
        "../../../../outside.txt",
        "/etc/passwd",
        "C:/Windows/system.ini",
        "include/../../outside.txt",
    ] {
        let pak = files(&[(name, b"boom")]);
        assert_eq!(
            refused(&pak),
            vec![Problem::Escapes {
                name: name.to_owned()
            }],
            "{name}"
        );
    }
    let pak = zip(&[Entry::Folder("../")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::Escapes {
            name: "../".to_owned()
        }]
    );
}

#[test]
fn unpack_says_which_entry_leaves_the_folder_as_story_24_shows() {
    let pak = files(&[
        (".pak.json", br#"{ "pak": 1 }"#),
        ("../../../../outside.txt", b"boom"),
    ]);
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::Escapes {
            name: "../../../../outside.txt".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_names_that_are_not_plain_paths() {
    let cases = [
        ("include\\sys.h", PathError::Backslash),
        ("include//sys.h", PathError::Untidy),
        ("./sys.h", PathError::Untidy),
        ("include/./sys.h", PathError::Untidy),
        ("sys\n.h", PathError::Control),
    ];
    for (name, cause) in cases {
        let pak = files(&[(name, b"x")]);
        assert_eq!(
            refused(&pak),
            vec![Problem::BadPath {
                name: name.to_owned(),
                cause
            }],
            "{name:?}"
        );
    }
}

#[test]
fn unpack_refuses_symbolic_links() {
    let pak = zip(&[Entry::Link("include/sys.h", "/etc/passwd")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::Link {
            name: "include/sys.h".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_special_files() {
    let mut pak = files(&[("pipe", b"")]);
    // The top half of a central record's external attributes is the Unix mode: here, a pipe.
    let record = records(&pak, *b"PK\x01\x02")[0];
    set_u32(&mut pak, record + 38, 0o010_644 << 16);
    assert_eq!(
        refused(&pak),
        vec![Problem::Special {
            name: "pipe".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_anything_git_would_read_as_its_own() {
    for name in [
        ".git/hooks/pre-commit",
        "src/.git/config",
        ".GIT/config",
        ".Git/hooks/post-checkout",
        ".git./config",
        ".git /config",
        ".git::$INDEX_ALLOCATION/config",
        "GIT~1/config",
        ".g\u{200c}it/config",
        "vendor/.git",
    ] {
        let pak = files(&[(name, b"[core]\n")]);
        assert_eq!(
            refused(&pak),
            vec![Problem::Git {
                name: name.to_owned()
            }],
            "{name:?}"
        );
    }
    let pak = zip(&[Entry::Folder(".git/")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::Git {
            name: ".git/".to_owned()
        }]
    );
}

#[test]
fn unpack_keeps_names_that_only_look_like_git() {
    let pak = files(&[
        (".github/workflows/ci.yml", b"on: push\n"),
        (".gitignore", b"build/\n"),
        ("lib.git/x", b"x"),
        ("git/x", b"x"),
    ]);
    let unpacked = unpack(&pak, &Limits::default()).expect("archive unpacks");
    assert_eq!(unpacked.len(), 4);
}

#[test]
fn unpack_refuses_paths_that_differ_only_by_case_as_story_24_shows() {
    let pak = files(&[
        (".pak.json", br#"{ "pak": 1 }"#),
        ("include/sys.inc", b"; one"),
        ("include/SYS.inc", b"; two"),
    ]);
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::CaseClash {
            paths: vec![path("include/SYS.inc"), path("include/sys.inc")]
        }]
    );
}

#[test]
fn unpack_names_every_path_in_one_case_clash() {
    let pak = files(&[("a.h", b"1"), ("A.h", b"2"), ("a.H", b"3")]);
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::CaseClash {
            paths: vec![path("A.h"), path("a.H"), path("a.h")]
        }]
    );
}

#[test]
fn unpack_refuses_a_file_that_is_also_a_folder() {
    let pak = files(&[("include", b"x"), ("include/sys.h", b"h")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::FileAndFolder {
            path: path("include")
        }]
    );
    let pak = files(&[("Include", b"x"), ("include/sys.h", b"h")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::CaseClash {
            paths: vec![path("Include"), path("include")]
        }]
    );
    let pak = zip(&[Entry::Folder("include/"), Entry::File("include", b"x")]);
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::FileAndFolder {
            path: path("include")
        }]
    );
}

#[test]
fn unpack_refuses_a_name_listed_twice() {
    // The second name is `Ça` in the old DOS code page; the zip reader shows both as `Ça`.
    let mut pak = files(&[("Ça", b"one"), ("qa", b"two")]);
    let names: Vec<usize> = pak
        .windows(2)
        .enumerate()
        .filter(|(_, window)| *window == b"qa")
        .map(|(start, _)| start)
        .collect();
    assert_eq!(
        names.len(),
        2,
        "the name sits in the local and central records"
    );
    for start in names {
        pak[start] = 0x80;
    }
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::Twice {
            name: "Ça".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_an_archive_over_the_limit_per_package() {
    let pak = files(&[("a", b"x")]);
    let limits = Limits {
        package: 10,
        ..Limits::default()
    };
    let size = u64::try_from(pak.len()).expect("small archive");
    assert_eq!(
        problems(&pak, &limits),
        vec![Problem::PackageTooLarge { size, limit: 10 }]
    );
}

#[test]
fn unpack_refuses_more_entries_than_the_limit() {
    let pak = files(&[("a", b"1"), ("b", b"2")]);
    let limits = Limits {
        entries: 1,
        ..Limits::default()
    };
    assert_eq!(
        problems(&pak, &limits),
        vec![Problem::TooManyEntries { count: 2, limit: 1 }]
    );
}

#[test]
fn unpack_refuses_a_file_over_the_limit_per_file() {
    let pak = files(&[("fits", b"1234"), ("big.bin", b"12345")]);
    let limits = Limits {
        file: 4,
        ..Limits::default()
    };
    assert_eq!(
        problems(&pak, &limits),
        vec![Problem::FileTooLarge {
            path: path("big.bin"),
            size: 5,
            limit: 4
        }]
    );
}

#[test]
fn unpack_refuses_files_over_the_limit_in_total() {
    let pak = files(&[("a", b"1234"), ("b", b"5678")]);
    let limits = Limits {
        total: 6,
        ..Limits::default()
    };
    assert_eq!(
        problems(&pak, &limits),
        vec![Problem::TotalTooLarge { size: 8, limit: 6 }]
    );
}

#[test]
fn install_limits_are_the_spec_defaults() {
    assert_eq!(
        Limits::default(),
        Limits {
            package: 67_108_864,
            file: 67_108_864,
            total: 268_435_456,
            entries: 10_000,
        }
    );
}

#[test]
fn unpack_refuses_a_file_that_unpacks_to_another_size_than_listed() {
    let mut pak = files(&[("a.bin", b"hello world")]);
    // A local record gives the unpacked size at byte 22, a central record at byte 24.
    for record in records(&pak, *b"PK\x03\x04") {
        set_u32(&mut pak, record + 22, 5);
    }
    for record in records(&pak, *b"PK\x01\x02") {
        set_u32(&mut pak, record + 24, 5);
    }
    assert_eq!(
        refused(&pak),
        vec![Problem::WrongSize {
            path: path("a.bin")
        }]
    );
    let mut pak = files(&[("a.bin", b"hello world")]);
    for record in records(&pak, *b"PK\x03\x04") {
        set_u32(&mut pak, record + 22, 20);
    }
    for record in records(&pak, *b"PK\x01\x02") {
        set_u32(&mut pak, record + 24, 20);
    }
    assert_eq!(
        refused(&pak),
        vec![Problem::WrongSize {
            path: path("a.bin")
        }]
    );
}

#[test]
fn unpack_refuses_a_name_repeated_as_written() {
    // The zip reader keeps only the last of two entries with one name; pak must see both.
    let mut pak = files(&[("zq", b"benign"), ("zw", b"EVIL!!")]);
    let names: Vec<usize> = pak
        .windows(2)
        .enumerate()
        .filter(|(_, window)| *window == b"zw")
        .map(|(start, _)| start)
        .collect();
    assert_eq!(
        names.len(),
        2,
        "the name sits in the local and central records"
    );
    for start in names {
        pak[start + 1] = b'q';
    }
    assert_eq!(
        refused(&pak),
        vec![Problem::Twice {
            name: "zq".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_more_declared_entries_than_the_limit_before_reading_them() {
    let mut pak = files(&[("a", b"1")]);
    let end = records(&pak, *b"PK\x05\x06")[0];
    pak[end + 8..end + 10].copy_from_slice(&60_000_u16.to_le_bytes());
    pak[end + 10..end + 12].copy_from_slice(&60_000_u16.to_le_bytes());
    assert_eq!(
        refused(&pak),
        vec![Problem::TooManyEntries {
            count: 60_000,
            limit: 10_000
        }]
    );
}

#[test]
fn unpack_refuses_an_archive_trailed_by_more_end_records() {
    let mut pak = files(&[("a", b"1")]);
    for _ in 0..2_000 {
        pak.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        pak.extend_from_slice(&9_000_u16.to_le_bytes());
        pak.extend_from_slice(&9_000_u16.to_le_bytes());
        pak.extend_from_slice(&[0; 10]);
    }
    let problems = refused(&pak);
    assert!(
        matches!(problems.as_slice(), [Problem::NotZip { .. }]),
        "{problems:?}"
    );
}

#[test]
fn unpack_refuses_encrypted_entries_and_unknown_compression() {
    // A local record keeps its flags at byte 6 and its method at 8; a central record at 8 and 10.
    let mut compressed = files(&[("a.bin", b"hello")]);
    for record in records(&compressed, *b"PK\x03\x04") {
        compressed[record + 8] = 12;
    }
    for record in records(&compressed, *b"PK\x01\x02") {
        compressed[record + 10] = 12;
    }
    let mut encrypted = files(&[("a.bin", b"hello")]);
    for record in records(&encrypted, *b"PK\x03\x04") {
        encrypted[record + 6] |= 1;
    }
    for record in records(&encrypted, *b"PK\x01\x02") {
        encrypted[record + 8] |= 1;
    }
    for pak in [compressed, encrypted] {
        assert_eq!(
            refused(&pak),
            vec![Problem::Unsupported {
                name: "a.bin".to_owned()
            }]
        );
    }
}

#[test]
fn unpack_refuses_names_macos_or_windows_read_as_one() {
    let pairs = [
        ("include/sys.h", "include/\u{17f}ys.h"),
        ("a\u{3c2}", "a\u{3c3}"),
        ("a.h", "a.h."),
        ("a.h", "a.h::$DATA"),
        ("a.h", "a\u{200c}.h"),
    ];
    for (one, other) in pairs {
        let pak = files(&[(one, b"1"), (other, b"2")]);
        let mut expected = vec![path(one), path(other)];
        expected.sort();
        assert_eq!(
            refused(&pak),
            vec![Problem::CaseClash { paths: expected }],
            "{one:?} {other:?}"
        );
    }
    let pak = files(&[(".g\u{131}t/hooks/pre-commit", b"x")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::Git {
            name: ".g\u{131}t/hooks/pre-commit".to_owned()
        }]
    );
}

#[test]
fn unpack_refuses_folders_that_differ_only_by_case() {
    let pak = files(&[("Include/a.h", b"1"), ("include/b.h", b"2")]);
    assert_eq!(
        refused(&pak),
        vec![Problem::CaseClash {
            paths: vec![path("Include"), path("include")]
        }]
    );
}

#[test]
fn unpack_handles_deep_paths_in_time_linear_in_their_length() {
    let deep = "a/".repeat(16_000);
    let names: Vec<String> = (0..4).map(|index| format!("{deep}{index}")).collect();
    let entries: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), b"x".as_slice()))
        .collect();
    let unpacked = unpack(&files(&entries), &Limits::default()).expect("archive unpacks");
    assert_eq!(unpacked.len(), 4);
}

#[test]
fn unpack_refuses_what_is_not_a_zip() {
    let problems = refused(b"not a zip at all");
    assert!(
        matches!(problems.as_slice(), [Problem::NotZip { .. }]),
        "{problems:?}"
    );
}

#[test]
fn unpack_refuses_a_damaged_entry() {
    let mut pak = files(&[("a.txt", b"hello")]);
    let start = pak
        .windows(5)
        .position(|window| window == b"hello")
        .expect("stored bytes are in the archive");
    pak[start] = b'j';
    let problems = refused(&pak);
    assert!(
        matches!(problems.as_slice(), [Problem::Damaged { name, .. }] if name == "a.txt"),
        "{problems:?}"
    );
}

#[test]
fn unpack_refuses_every_cut_short_archive() {
    let archive = pack::write(&[(&path("a.txt"), b"hello".as_slice())]).expect("archive written");
    for length in 0..archive.bytes.len() {
        assert!(
            unpack(&archive.bytes[..length], &Limits::default()).is_err(),
            "cut at {length}"
        );
    }
}

#[test]
fn unpack_survives_any_one_flipped_bit() {
    let archive = pack::write(&[(&path("a.txt"), b"hello".as_slice())]).expect("archive written");
    for byte in 0..archive.bytes.len() {
        for bit in 0..8 {
            let mut pak = archive.bytes.clone();
            pak[byte] ^= 1 << bit;
            // Some bits, such as the time, change nothing; no bit may make it panic.
            let _ = unpack(&pak, &Limits::default());
        }
    }
}

#[test]
fn unpack_refuses_a_listed_size_too_large_to_hold_before_reading_it() {
    let mut pak = files(&[("a.bin", b"hello")]);
    for record in records(&pak, *b"PK\x01\x02") {
        set_u32(&mut pak, record + 24, u32::MAX);
    }
    assert_eq!(
        refused(&pak),
        vec![
            Problem::FileTooLarge {
                path: path("a.bin"),
                size: u64::from(u32::MAX),
                limit: 67_108_864
            },
            Problem::TotalTooLarge {
                size: u64::from(u32::MAX),
                limit: 268_435_456
            },
        ]
    );
}

#[test]
fn unpack_reports_every_problem_not_only_the_first() {
    let pak = zip(&[
        Entry::File("../x", b"boom"),
        Entry::Link("l", "/etc/passwd"),
        Entry::File("a", b"1"),
        Entry::File("A", b"2"),
    ]);
    assert_eq!(
        refused(&pak),
        vec![
            Problem::Escapes {
                name: "../x".to_owned()
            },
            Problem::Link {
                name: "l".to_owned()
            },
            Problem::CaseClash {
                paths: vec![path("A"), path("a")]
            },
        ]
    );
}

#[test]
fn an_unsafe_package_reads_as_damaged_or_unsafe_and_shows_none_of_its_names() {
    let pak = files(&[("a\u{1b}[2J", b"x")]);
    let error = unpack(&pak, &Limits::default()).expect_err("archive refused");
    assert_eq!(
        error.problems(),
        [Problem::BadPath {
            name: "a\u{1b}[2J".to_owned(),
            cause: PathError::Control
        }]
    );
    let error = ReadError::Unsafe(error);
    assert_eq!(
        error.explain("../x.pak").to_string(),
        "../x.pak is damaged or unsafe"
    );
    assert_eq!(
        error.resolve("../x.pak").map(|step| step.to_string()),
        Some("get a fresh copy of ../x.pak".to_owned())
    );
}

#[test]
fn a_package_only_over_a_size_limit_reads_as_too_big_with_no_fresh_copy() {
    for problem in [
        Problem::FileTooLarge {
            path: path("big.bin"),
            size: 67_108_865,
            limit: 67_108_864,
        },
        Problem::PackageTooLarge {
            size: 900,
            limit: 800,
        },
    ] {
        let error = ReadError::Unsafe(problem.into());
        assert_eq!(
            error.explain("../big.pak").to_string(),
            "../big.pak is too big for pak to install"
        );
        assert_eq!(error.resolve("../big.pak"), None);
    }
}

#[test]
fn unpack_refuses_names_that_differ_only_by_how_an_accent_is_written() {
    let pak = files(&[
        ("include/caf\u{e9}.h", b"1"),
        ("include/cafe\u{301}.h", b"2"),
    ]);
    assert_eq!(
        refused(&pak),
        vec![Problem::CaseClash {
            paths: vec![path("include/cafe\u{301}.h"), path("include/caf\u{e9}.h")]
        }]
    );
}

#[test]
fn unpack_refuses_names_windows_keeps_for_devices() {
    let names = [
        "CON",
        "nul.h",
        "include/Com1.inc",
        "lpt9",
        "aux .h",
        "prn.tar.gz",
        "COM\u{b9}",
        "conin$",
        "lib/aux/a.s",
    ];
    for name in names {
        let pak = files(&[(name, b"x")]);
        assert_eq!(
            refused(&pak),
            vec![Problem::Device {
                name: name.to_owned()
            }],
            "{name:?}"
        );
    }
    let kept = files(&[
        ("console.h", b"1"),
        ("com10.h", b"2"),
        ("lpt.h", b"3"),
        ("null.h", b"4"),
        ("auxiliary/a.s", b"5"),
    ]);
    assert_eq!(
        unpack(&kept, &Limits::default()).map(|files| files.len()),
        Ok(5)
    );
}

#[test]
fn unpack_allowing_names_unpacks_clashing_and_device_names_with_a_warning_for_each() {
    let pak = files(&[
        ("include/Sys.h", b"1"),
        ("include/sys.h", b"2"),
        ("nul.h", b"3"),
    ]);
    let (unpacked, warnings) = unpack_allowing_names(&pak, &Limits::default()).expect("unpacks");
    let paths: Vec<&str> = unpacked.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["include/Sys.h", "include/sys.h", "nul.h"]);
    assert_eq!(
        warnings,
        [
            Problem::Device {
                name: "nul.h".to_owned()
            },
            Problem::CaseClash {
                paths: vec![path("include/Sys.h"), path("include/sys.h")]
            },
        ]
    );
}

#[test]
fn unpack_allowing_names_still_refuses_every_other_threat() {
    let pak = files(&[
        ("../evil.h", b"1"),
        (".git/hooks/pre-commit", b"2"),
        ("include/Sys.h", b"3"),
        ("include/sys.h", b"4"),
    ]);
    let error = unpack_allowing_names(&pak, &Limits::default()).expect_err("refused");
    assert_eq!(
        error.problems(),
        [
            Problem::Escapes {
                name: "../evil.h".to_owned()
            },
            Problem::Git {
                name: ".git/hooks/pre-commit".to_owned()
            },
        ]
    );
}

#[test]
fn fsnames_errors_offer_the_flag_only_when_every_problem_is_a_name() {
    let pak = files(&[("a.h", b"1"), ("A.h", b"2"), ("nul.h", b"3")]);
    let error = ReadError::Unsafe(unpack(&pak, &Limits::default()).unwrap_err());
    assert_eq!(
        error.explain("./names.pak").to_string(),
        "./names.pak has names some file systems refuse"
    );
    assert_eq!(
        error.resolve("./names.pak").unwrap().to_string(),
        "pak install ./names.pak --allow-fsnames"
    );
    let pak = files(&[("../escape", b"1"), ("nul.h", b"2")]);
    let error = ReadError::Unsafe(unpack(&pak, &Limits::default()).unwrap_err());
    assert_eq!(
        error.explain("./names.pak").to_string(),
        "./names.pak is damaged or unsafe"
    );
    assert_eq!(
        error.resolve("./names.pak").unwrap().to_string(),
        "get a fresh copy of ./names.pak"
    );
}

#[test]
fn copied_keeps_only_the_build_files_with_their_own_checksum() {
    let text = br#"{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["lib"],
        "profiles": { "nrom": ["cfg/nrom.cfg"], "unrom": ["cfg/unrom.cfg"] } }"#;
    let file = |name: &str, bytes: &[u8]| Unpacked {
        path: path(name),
        bytes: bytes.to_vec(),
    };
    let folder = [
        file(".pak.json", text),
        file("README.md", b"read me"),
        file("cfg/nrom.cfg", b"nrom"),
        file("cfg/unrom.cfg", b"unrom"),
        file("lib/libnes.lib", b"lib"),
    ];
    let package = super::Package::from_files(folder.to_vec()).unwrap();
    let archive: Vec<&ArchivePath> = folder.iter().map(|file| &file.path).collect();
    let build = pack::build(
        &package.manifest,
        Some("unrom"),
        &crate::manifest::Manifest::default(),
        &archive,
    )
    .unwrap();
    let copied = package.clone().copied(&build);
    let paths: Vec<&str> = copied.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, [".pak.json", "cfg/unrom.cfg", "lib/libnes.lib"]);
    let subset = super::Package::from_files(vec![
        file(".pak.json", text),
        file("cfg/unrom.cfg", b"unrom"),
        file("lib/libnes.lib", b"lib"),
    ])
    .unwrap();
    assert_eq!(copied.cksum, subset.cksum);
    assert_ne!(copied.cksum, package.cksum);
}

#[test]
fn peers_refuses_a_missing_peer_of_an_unselected_candidate() {
    let project = crate::manifest::parse(
        r#"{"pak":1,"dependencies":{"a1":{"pak":"file:./a1.pak"},"a2":{"pak":"file:./a2.pak"}},"use":["a1"]}"#,
    )
    .unwrap()
    .manifest;
    let package = |text: &[u8]| {
        super::Package::from_files(vec![Unpacked {
            path: path(".pak.json"),
            bytes: text.to_vec(),
        }])
        .unwrap()
    };
    let selected = package(br#"{"pak":1,"name":"@acme/a","version":"1.0.0"}"#);
    let candidate = package(
        br#"{"pak":1,"name":"@acme/a","version":"2.0.0","peerDependencies":{"@acme/missing":"1"}}"#,
    );
    let used = [crate::paks::Used {
        name: selected.name.clone(),
        version: selected.version.clone(),
        profile: None,
    }];
    let error = super::peers(
        &project,
        &[("a1", &selected), ("a2", &candidate)],
        &used,
        false,
    )
    .expect_err("an unselected candidate still needs its peers");
    assert_eq!(
        error.problems(),
        [super::PeerProblem::Missing {
            package: candidate.name,
            peer: "@acme/missing".to_owned(),
        }]
    );
}
