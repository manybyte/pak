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

//! Build paths in dependency order, and the roots for short and owner includes.

use std::collections::BTreeMap;

use super::{SHORT_FOLDER, folder, link};
use crate::init::INSTALL_FOLDER;
use crate::manifest::{Manifest, PackageName, Source, same_names};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};
use crate::pack::{Build, HeaderFolder, INCLUDE_KIND};

/// A package the build links, as installed.
#[derive(Debug, Clone, Copy)]
pub struct Installed<'a> {
    pub name: &'a PackageName,
    pub version: &'a crate::lock::Version,
    pub manifest: &'a Manifest,
    pub build: &'a Build,
}

impl Installed<'_> {
    /// This package's header folders and their long include roots relative to `.paks`.
    pub fn header_roots(&self) -> impl Iterator<Item = (String, &HeaderFolder)> {
        self.build
            .headers
            .iter()
            .enumerate()
            .map(|(index, header)| {
                let root = if index == 0 {
                    link(self.name).to_string()
                } else {
                    format!("{}/{}", folder(self.name, self.version), header.folder)
                };
                (root, header)
            })
    }

    /// This package's files of `kind`, matching the project's glossary, in build order.
    #[must_use]
    pub fn paths(&self, kind: &str, glossary: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        let kinds = same_names(glossary, kind);
        let folder = folder(self.name, self.version);
        self.build
            .of_kind(&kinds)
            .map(|path| format!("{INSTALL_FOLDER}/{folder}/{path}"))
            .collect()
    }
}

/// Packages that depend on each other in a circle, so none can come before the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle(pub Vec<PackageName>);

impl ToMessage for Cycle {
    fn to_message(&self) -> Message {
        Message::new(Id::Cycle).with(
            "packages",
            Value::list(self.0.iter().map(ToString::to_string), Join::And),
        )
    }
}

display_as_message!(Cycle);

impl std::error::Error for Cycle {}

/// The paths `pak path --kind <kind>` prints for `linked`, given in `.pak.json` order: the
/// include roots for `include`, else each file of `kind` from `.paks`. A kind matches each name
/// the project's `glossary` says means the same.
///
/// # Errors
///
/// Returns the packages that depend on each other in a cycle.
pub fn paths(
    kind: &str,
    glossary: &BTreeMap<String, Vec<String>>,
    linked: &[Installed<'_>],
) -> Result<Vec<String>, Cycle> {
    let kinds = same_names(glossary, kind);
    let ordered = link_order(linked)?;
    if kinds.contains(&INCLUDE_KIND) {
        return Ok(vec![
            format!("{INSTALL_FOLDER}/{SHORT_FOLDER}"),
            INSTALL_FOLDER.to_owned(),
        ]);
    }
    let mut paths = Vec::new();
    for package in ordered {
        paths.extend(package.paths(kind, glossary));
    }
    Ok(paths)
}

/// `linked`, each package before the packages it depends on, and otherwise in the order given.
pub(super) fn link_order<'a>(linked: &[Installed<'a>]) -> Result<Vec<Installed<'a>>, Cycle> {
    let mut left = linked.to_vec();
    let mut ordered = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let Some(next) = left.iter().position(|package| {
            !left
                .iter()
                .any(|other| depends_on(other.manifest, package.name))
        }) else {
            return Err(Cycle(
                left.iter().map(|package| package.name.clone()).collect(),
            ));
        };
        ordered.push(left.remove(next));
    }
    Ok(ordered)
}

/// Whether `manifest` depends on the package `name`. A `.pak` file or GitHub dependency names
/// its package only inside the archive, so it isn't counted.
fn depends_on(manifest: &Manifest, name: &PackageName) -> bool {
    manifest
        .dependencies
        .iter()
        .any(|dependency| match &dependency.source {
            Source::Registry { name: wanted, .. } | Source::Path { name: wanted, .. } => {
                wanted == name
            }
            Source::File { .. } | Source::Github { .. } => false,
        })
}
