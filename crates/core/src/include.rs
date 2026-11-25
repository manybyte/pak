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

//! The short include view for the packages one build links.

use std::collections::{BTreeMap, BTreeSet};

use crate::fsname::fold;
use crate::manifest::PackageName;
use crate::message::{Id, Join, Message, Value};
use crate::pack::{ArchivePath, Layout};
use crate::paks::Installed;
use crate::shown::Shown;

/// The short include folder inside `.paks`.
pub const SHORT_FOLDER: &str = ".short";

/// One file in the short include view.
#[derive(Debug, PartialEq, Eq)]
pub enum IncludeEntry {
    /// A link target relative to the folder holding the link.
    Link(String),
    /// Build errors for an ambiguous include.
    Stub(String),
}

/// The entire short include view and its diagnostics.
#[derive(Debug, Default)]
pub struct IncludeView {
    /// The entries at paths relative to the short include folder.
    pub entries: BTreeMap<ArchivePath, IncludeEntry>,
    /// The ambiguous short paths and how to reach each file.
    pub warnings: Vec<Message>,
}

pub(crate) fn view(linked: &[Installed<'_>]) -> IncludeView {
    let mut answers = BTreeMap::new();
    for package in linked {
        for (root, header) in package.header_roots() {
            for file in &header.files {
                let (_, files) = answers
                    .entry(folded(file))
                    .or_insert_with(|| (file, Vec::new()));
                files.push((package.name, format!("{root}/{file}")));
            }
        }
    }

    let mut view = IncludeView::default();
    let mut paths: Vec<_> = answers.values().collect();
    paths.sort_by_key(|(path, _)| *path);
    let mut layout = Layout::default();
    for (path, files) in paths {
        let entry = if let [(_, reach)] = files.as_slice() {
            let up = "../".repeat(path.as_str().matches('/').count() + 1);
            IncludeEntry::Link(format!("{up}{reach}"))
        } else {
            let packages: BTreeSet<_> = files.iter().map(|(package, _)| package).collect();
            let id = if packages.len() == files.len() {
                Id::InTwoPackages
            } else {
                Id::TwoFiles
            };
            let clash = Message::new(id)
                .with("path", Shown(path.as_str()))
                .with("count", files.len());
            view.warnings.push(clash.clone().with(
                "advice",
                Message::new(Id::IncludeInstead).with("choices", reaches(files, "", "\"")),
            ));
            IncludeEntry::Stub(stub(&clash, files))
        };
        view.entries.insert((*path).clone(), entry);
        layout.add(path, false);
    }
    for path in layout.files_and_folders_folded() {
        let key = folded(&path);
        let (_, files) = &answers[&key];
        let inside = format!("{key}/");
        let elsewhere = answers
            .range(inside.clone()..)
            .take_while(|(path, _)| path.starts_with(&inside))
            .flat_map(|(_, (_, folder_files))| folder_files)
            .any(|(package, _)| files.iter().all(|(own, _)| own != package));
        let id = if elsewhere {
            Id::FolderElsewhere
        } else {
            Id::AlsoFolder
        };
        view.entries.remove(&path);
        view.warnings.push(
            Message::new(id)
                .with("path", Shown(path.as_str()))
                .with("choices", reaches(files, "", "")),
        );
    }
    view
}

fn stub(clash: &Message, files: &[(&PackageName, String)]) -> String {
    let replace = |directive, quote| {
        clash
            .clone()
            .with(
                "advice",
                Message::new(Id::ReplaceInclude).with("choices", reaches(files, directive, quote)),
            )
            .to_string()
    };
    // ca65's string escapes are opt-in.
    let ca65 = replace(".include ", "'").replace('"', "\\x22");
    let rgbds = replace("INCLUDE ", "\"")
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('{', "\\{")
        .replace('}', "\\}");
    let c = replace("#include ", "\"");
    format!(".error \"{ca65}\"\nFAIL \"{rgbds}\"\n#error {c}\n")
}

/// The paths from `.paks` that reach the individual files.
fn reaches(files: &[(&PackageName, String)], directive: &str, quote: &str) -> Value {
    Value::list(
        files
            .iter()
            .map(|(_, reach)| format!("{directive}{quote}{}{quote}", Shown(reach))),
        Join::Or,
    )
}

/// `path` as the loosest file system reads it, segment by segment.
fn folded(path: &ArchivePath) -> String {
    path.as_str()
        .split('/')
        .map(fold)
        .collect::<Vec<_>>()
        .join("/")
}
