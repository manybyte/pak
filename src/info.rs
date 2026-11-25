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

//! `pak info`: reads package metadata without installing, building or saving anything.

use std::path::Path;

use pak_core::info;
use pak_core::lock::Version;
use pak_core::manifest::{self, Source};
use pak_core::message::{Id, Message};
use pak_core::paks::{Location, Used};
use pak_core::tags;

use crate::github::Reader;
use crate::output::{self, Failure};
use crate::{install, installed, lockfile, project};

/// Inspects a GitHub source, local archive, local folder or installed package name.
pub fn run(root: &Path, argument: &str) -> Result<(), Failure> {
    let lines = if manifest::is_github_argument(argument) {
        github(argument)?
    } else if argument.starts_with("./") || argument.starts_with("../") {
        let location = install::local(root, argument)?;
        let manifest = match &location {
            Location::File(path) => install::read_package(root, path)?.manifest,
            Location::Folder(path) => project::load(&root.join(path.as_str()))?.1.manifest,
            Location::Github { .. } => unreachable!("a local argument is a file or folder"),
        };
        let versions = manifest
            .version
            .clone()
            .map(Version::Release)
            .into_iter()
            .collect::<Vec<_>>();
        info::report(&manifest, &versions)
    } else {
        installed(root, argument)?
    };
    for line in lines {
        output::done(&line);
    }
    Ok(())
}

fn github(argument: &str) -> Result<Vec<Message>, Failure> {
    let Source::Github { repo, pin } = manifest::github_argument(argument)? else {
        unreachable!("the manifest parser accepted a GitHub argument")
    };
    let reader = Reader::new();
    let (location, refs) = reader.select(&repo, pin.as_ref())?;
    let manifest = reader.manifest(&location)?;
    let versions = tags::version_tags(&refs)
        .into_iter()
        .map(|tag| Version::Release(tag.version))
        .collect::<Vec<_>>();
    Ok(info::report(&manifest, &versions))
}

fn installed(root: &Path, argument: &str) -> Result<Vec<Message>, Failure> {
    let lock = lockfile::read(root)?.unwrap_or_default();
    let selected = info::installed(&lock, argument)
        .map_err(|error| Failure::many(error.messages()).resolve(Message::new(Id::RunInstall)))?;
    let mut lines = Vec::new();
    for id in selected {
        let manifest = installed::manifest(
            root,
            &Used {
                name: id.name.clone(),
                version: id.version.clone(),
                profile: None,
            },
        )?;
        let versions = lock
            .packages()
            .keys()
            .filter(|other| other.name == id.name)
            .map(|other| other.version.clone())
            .collect::<Vec<_>>();
        lines.extend(info::report(&manifest, &versions));
    }
    Ok(lines)
}
