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

//! The project's `pak.lock`: read from the project folder and saved whole.

#[cfg(test)]
mod tests;

use std::fs;
use std::io;
use std::path::Path;

use pak_core::lock::{self, FILE_NAME, Lock};
use pak_core::message::{Id, Message, io_reason};

use crate::output::Failure;
use crate::save;

/// The project's lockfile; `None` when it has none yet. A broken one is reported and left as it
/// is, never replaced.
pub fn read(root: &Path) -> Result<Option<Lock>, Failure> {
    let text = match fs::read_to_string(root.join(FILE_NAME)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(Failure::new(
                Message::new(Id::CantRead)
                    .with("file", FILE_NAME)
                    .with("reason", io_reason(error.kind())),
            ));
        }
    };
    Ok(Some(lock::parse(&text)?))
}

/// Saves `lock` as the project's lockfile, whole.
pub fn save(root: &Path, lock: &Lock) -> Result<(), Failure> {
    save::reported(
        FILE_NAME,
        save::whole(&root.join(FILE_NAME), lock.to_text().as_bytes()),
    )
}

impl From<lock::Error> for Failure {
    fn from(error: lock::Error) -> Self {
        lock::failure(&error).into()
    }
}
