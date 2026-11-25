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

//! The project's install folder, `.paks/`: where each package's versioned folder and its
//! version-free link go, what `pak install` changes there, and what `pak path --kind` prints.

mod check;
mod path;
mod plan;
#[cfg(test)]
mod tests;
mod verify;

use crate::install::{self, Package, Unpacked};
use crate::lock::Version;
use crate::manifest::{Manifest, PackageName};
use crate::pack::{self, ArchivePath, Build, Cksum};

pub use crate::include::{IncludeEntry, IncludeView, SHORT_FOLDER};
pub use check::{include_view, include_warnings, linked_twice, warnings};
pub use path::{Cycle, Installed, paths};
pub use plan::{
    Dependency, Error, InstallState, Line, Location, Plan, Present, Problem, Selection, failure,
    plan, resolve,
};
pub use verify::verify;

/// What a package's folder holds: the files `build` gets.
#[must_use]
pub fn installed_files(package: &Package, build: &Build) -> Vec<Unpacked> {
    selected_files(package, build).cloned().collect()
}

/// The checksum of the files `build` gets, when it differs from the package's checksum.
#[must_use]
pub fn installed_cksum(package: &Package, build: &Build) -> Option<Cksum> {
    let installed = install::cksum(selected_files(package, build));
    (installed != package.cksum).then_some(installed)
}

/// The installed profile, when exactly one profile accounts for all the files in the folder.
#[must_use]
pub fn installed_profile(
    package: &Manifest,
    project: &Manifest,
    paths: &[&ArchivePath],
) -> Option<String> {
    let covers = |profile| {
        pack::build(package, profile, project, paths)
            .is_ok_and(|build| build.files.len() == paths.len())
    };
    if covers(None) {
        return None;
    }
    let mut profiles = package
        .profiles
        .iter()
        .filter(|(name, _)| covers(Some(name)));
    let (profile, _) = profiles.next()?;
    profiles.next().is_none().then(|| profile.clone())
}

fn selected_files<'a>(
    package: &'a Package,
    build: &'a Build,
) -> impl Iterator<Item = &'a Unpacked> {
    package
        .files
        .iter()
        .filter(|file| build.files.contains(&file.path))
}

/// A package's versioned folder in `.paks/`: `@manybyte/libnes@0.2.1`.
///
/// # Panics
///
/// Never: a package name and a version make a plain path.
#[must_use]
pub fn folder(name: &PackageName, version: &Version) -> ArchivePath {
    ArchivePath::parse(&format!("{name}@{version}"))
        .expect("a package name and a version make a plain path")
}

/// A package's link with no version in `.paks/`: `@manybyte/libnes`.
///
/// # Panics
///
/// Never: a package name is a plain path.
#[must_use]
pub fn link(name: &PackageName) -> ArchivePath {
    ArchivePath::parse(&name.to_string()).expect("a package name is a plain path")
}

/// What a package's link points at, relative to the owner's folder it is in: the header
/// folder of the version the build uses, `libnes@0.2.1/inc`.
#[must_use]
pub fn link_target(name: &PackageName, version: &Version, header: &ArchivePath) -> String {
    format!("{}@{version}/{header}", name.name())
}

/// One package and the profile its build uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Used {
    pub name: PackageName,
    pub version: Version,
    pub profile: Option<String>,
}
