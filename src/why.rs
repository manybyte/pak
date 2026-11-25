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

//! `pak why`: reads the installed manifests and reports each requirement chain.

use std::collections::BTreeMap;
use std::path::Path;

use pak_core::lock::{Lock, PackageVersion};
use pak_core::manifest::Manifest;
use pak_core::paks::Used;
use pak_core::why;

use crate::output::{self, Failure};
use crate::{installed, lockfile, project};

/// Prints one complete chain per line, without fetching or changing packages.
pub fn run(root: &Path, package: &str) -> Result<(), Failure> {
    let (_, parsed) = project::load(root)?;
    let project = parsed.manifest;
    let lock = lockfile::read(root)?.unwrap_or_default();
    let manifests = manifests(root, &project, &lock)?;
    let lines = why::explain(&project, &lock, &manifests, package)
        .map_err(|error| Failure::from(error.failure()))?;
    for line in lines {
        output::done(&line);
    }
    Ok(())
}

/// Reads the locked packages using the profiles selected by this installation.
pub(crate) fn manifests(
    root: &Path,
    project: &Manifest,
    lock: &Lock,
) -> Result<BTreeMap<PackageVersion, Manifest>, Failure> {
    let mut manifests = BTreeMap::new();
    for id in lock.packages().keys() {
        let profile = project
            .dependencies
            .iter()
            .find(|dependency| installed::locked_dependency(lock, dependency) == Some(id))
            .and_then(|dependency| dependency.profile.clone());
        let used = Used {
            name: id.name.clone(),
            version: id.version.clone(),
            profile,
        };
        let (manifest, _) = installed::build(root, &used, project)?;
        manifests.insert(id.clone(), manifest);
    }
    Ok(manifests)
}
