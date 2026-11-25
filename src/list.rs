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

//! `pak list`: the installed dependency tree, without fetching or writing packages.

use std::path::Path;

use pak_core::init::INSTALL_FOLDER;
use pak_core::list;
use pak_core::message::{Id, Message};
use pak_core::paks;

use crate::output::{self, Failure};
use crate::{lockfile, project, why};

/// Prints each dependency at its depth in the installed tree.
pub fn run(root: &Path) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let project = parsed.manifest;
    let lock = lockfile::read(root)?.unwrap_or_default();
    for id in lock.packages().keys() {
        let folder = root
            .join(INSTALL_FOLDER)
            .join(paks::folder(&id.name, &id.version).as_str());
        if std::fs::metadata(folder)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            return Err(Failure::new(
                Message::new(Id::NotInstalled)
                    .with("package", format!("{} {}", id.name, id.version)),
            )
            .resolve(Message::new(Id::RunInstall)));
        }
    }
    let manifests = why::manifests(root, &project, &lock)?;
    let lines =
        list::tree(&project, &lock, &manifests).map_err(|error| Failure::from(error.failure()))?;
    for line in lines {
        output::done(&line);
    }
    Ok(())
}
