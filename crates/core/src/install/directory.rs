// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
// Co-author:      Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Abhishek Mallepalli
// Copyright (c) 2026 Shawn Bullock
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

//! A strict first read of a zip's end record and central directory, before the zip reader sees
//! them. The reader tries every end record it finds and keeps one entry per repeated name; this
//! read accepts one end record whose directory lists exactly what it declares, counts every
//! entry, repeats included, and stops at the entry limit before anything is held in memory.

use std::collections::BTreeSet;

use super::{Error, Limits, Problem};
use crate::problems::Problems;

const END: [u8; 4] = *b"PK\x05\x06";
const END_SIZE: usize = 22;
const ZIP64_LOCATOR: [u8; 4] = *b"PK\x06\x07";
const ZIP64_LOCATOR_SIZE: usize = 20;
const CENTRAL: [u8; 4] = *b"PK\x01\x02";
const CENTRAL_SIZE: usize = 46;

/// Checks that `pak` ends in one plain end record, and that its central directory holds exactly
/// the entries it declares, no more than the limit, each under a name of its own.
pub(super) fn check(pak: &[u8], limits: &Limits) -> Result<(), Error> {
    let end = pak
        .windows(END.len())
        .rposition(|window| window == END)
        .ok_or_else(|| not_zip("it has no end record"))?;
    // The reader takes the last end record it finds, so that one must close the archive.
    let comment = u16_at(pak, end + 20).ok_or_else(|| not_zip("its end record is cut short"))?;
    if end + END_SIZE + usize::from(comment) != pak.len() {
        return Err(not_zip("its end record doesn't close the archive"));
    }
    let disk = u16_at(pak, end + 4);
    let directory_disk = u16_at(pak, end + 6);
    let on_disk = u16_at(pak, end + 8);
    let count = u16_at(pak, end + 10);
    let size = u32_at(pak, end + 12);
    let start = u32_at(pak, end + 16);
    let (Some(0), Some(0), Some(on_disk), Some(count), Some(size), Some(start)) =
        (disk, directory_disk, on_disk, count, size, start)
    else {
        return Err(not_zip("it spans several disks"));
    };
    let has_locator = end
        .checked_sub(ZIP64_LOCATOR_SIZE)
        .is_some_and(|locator| pak[locator..].starts_with(&ZIP64_LOCATOR));
    if has_locator || count == u16::MAX || size == u32::MAX || start == u32::MAX {
        return Err(not_zip(
            "it needs ZIP64 end records, which pak never writes",
        ));
    }
    if on_disk != count {
        return Err(not_zip("its end record counts its entries two ways"));
    }
    let count = usize::from(count);
    if count > limits.entries {
        return Err(Problems::new(vec![Problem::TooManyEntries {
            count,
            limit: limits.entries,
        }]));
    }
    let start = usize::try_from(start).unwrap_or(usize::MAX);
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    if start.checked_add(size) != Some(end) {
        return Err(not_zip(
            "its central directory doesn't end where its end record starts",
        ));
    }
    names(&pak[start..end], count)
}

/// Walks `count` central records filling `directory` exactly, and names each name used twice.
fn names(directory: &[u8], count: usize) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    let mut twice = BTreeSet::new();
    let mut at = 0;
    for _ in 0..count {
        let record = directory.get(at..).unwrap_or_default();
        let (true, Some(name), Some(extra), Some(comment)) = (
            record.starts_with(&CENTRAL),
            u16_at(record, 28),
            u16_at(record, 30),
            u16_at(record, 32),
        ) else {
            return Err(not_zip(
                "its central directory holds fewer entries than it says",
            ));
        };
        let name_end = CENTRAL_SIZE + usize::from(name);
        let Some(name) = record.get(CENTRAL_SIZE..name_end) else {
            return Err(not_zip("its central directory is cut short"));
        };
        if !seen.insert(name) {
            twice.insert(name);
        }
        at += name_end + usize::from(extra) + usize::from(comment);
    }
    if at != directory.len() {
        return Err(not_zip("its central directory holds more than it says"));
    }
    Problems::unless_empty(
        twice
            .into_iter()
            .map(|name| Problem::Twice {
                name: String::from_utf8_lossy(name).into_owned(),
            })
            .collect(),
    )
}

fn not_zip(cause: &str) -> Error {
    Problems::new(vec![Problem::NotZip {
        cause: cause.to_owned(),
    }])
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let field = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(field.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(field.try_into().ok()?))
}
