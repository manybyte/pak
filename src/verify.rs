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

//! `pak verify`: checks every locked package's folder against `pak.lock`.

use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::message::{Id, Join, Message, Value};
use pak_core::paks;

use crate::output::{self, Failure};
use crate::{installed, lockfile, project};

/// Prints every matching package, and names every package with changed, added or missing files.
pub fn run(root: &Path) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let Some(lock) = lockfile::read(root)? else {
        // `pak install` writes no pak.lock for a project with nothing to install.
        if parsed.manifest.dependencies.is_empty() {
            return Ok(());
        }
        return Err(
            Failure::new(Message::new(Id::NotFound).with("path", "pak.lock"))
                .resolve(Message::new(Id::RunInstall)),
        );
    };
    let mut damaged = Vec::new();
    for (id, record) in lock.packages() {
        let folder = paks::folder(&id.name, &id.version);
        let files = installed::read(&root.join(INSTALL_FOLDER).join(folder.as_str())).ok();
        let matches = paks::verify(files.as_deref(), record.cksum(), record.installed());
        if matches {
            output::done(
                &Message::new(Id::Verified)
                    .with("package", id.name.to_string())
                    .with("version", id.version.to_string()),
            );
        } else {
            damaged.push(format!("{INSTALL_FOLDER}/{folder}"));
        }
    }
    if damaged.is_empty() {
        Ok(())
    } else {
        Err(Failure::many(
            damaged
                .iter()
                .map(|folder| Message::new(Id::Damaged).with("file", folder.as_str()))
                .collect(),
        )
        .resolve(Message::new(Id::DeleteAndInstall).with("file", Value::list(damaged, Join::And))))
    }
}
