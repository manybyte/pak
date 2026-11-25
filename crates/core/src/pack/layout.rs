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

//! Which archive paths are one file on a file system that folds names, and which file is also
//! a folder.

use std::collections::{BTreeMap, BTreeSet};

use super::ArchivePath;
use crate::fsname::fold;

/// The paths of an archive and every folder above them, each numbered once as written and once
/// as folded, by its parent's number and its last segment. No prefix is copied or folded twice,
/// so a deep path costs no more than its length.
#[derive(Default)]
pub(crate) struct Layout<'a> {
    /// (parent, segment) → number, for prefixes as written; 0 is the root.
    written: BTreeMap<(usize, &'a str), usize>,
    /// (parent, folded segment) → number, for prefixes as folded; 0 is the root.
    folded: BTreeMap<(usize, String), usize>,
    /// For written prefix `n`, at `n - 1`: the prefix and its folded number.
    prefixes: Vec<(&'a str, usize)>,
    /// Folded numbers used as a folder.
    folders: BTreeSet<usize>,
    /// Written numbers of the files.
    files: BTreeSet<usize>,
}

impl<'a> Layout<'a> {
    /// Adds a file, or a folder named by an entry of its own.
    pub(crate) fn add(&mut self, path: &'a ArchivePath, is_folder: bool) {
        let text = path.as_str();
        let (mut written_parent, mut folded_parent) = (0, 0);
        let mut start = 0;
        loop {
            let end = text[start..].find('/').map_or(text.len(), |at| start + at);
            let segment = &text[start..end];
            let next = self.prefixes.len() + 1;
            let written = *self
                .written
                .entry((written_parent, segment))
                .or_insert(next);
            let folded = if written == next {
                let folded_next = self.folded.len() + 1;
                let folded = *self
                    .folded
                    .entry((folded_parent, fold(segment)))
                    .or_insert(folded_next);
                self.prefixes.push((&text[..end], folded));
                folded
            } else {
                self.prefixes[written - 1].1
            };
            if end == text.len() {
                if is_folder {
                    self.folders.insert(folded);
                } else {
                    self.files.insert(written);
                }
                return;
            }
            self.folders.insert(folded);
            (written_parent, folded_parent, start) = (written, folded, end + 1);
        }
    }

    /// Each group of paths, files or folders, that differ only as file systems fold names, each
    /// group sorted and the groups in order of their first path. A clash inside a folder that
    /// already clashes is left to that folder's group.
    pub(crate) fn case_clashes(&self) -> Vec<Vec<ArchivePath>> {
        let mut by_folded: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        for (prefix, folded) in &self.prefixes {
            by_folded.entry(*folded).or_default().push(prefix);
        }
        let clashing: BTreeSet<usize> = by_folded
            .iter()
            .filter(|(_, prefixes)| prefixes.len() > 1)
            .map(|(folded, _)| *folded)
            .collect();
        let mut groups: Vec<Vec<ArchivePath>> = by_folded
            .into_values()
            .filter(|prefixes| prefixes.len() > 1)
            .filter(|prefixes| {
                !self
                    .parent_of(prefixes[0])
                    .is_some_and(|parent| clashing.contains(&parent))
            })
            .map(|prefixes| {
                let mut paths: Vec<ArchivePath> = prefixes.into_iter().map(plain).collect();
                paths.sort();
                paths
            })
            .collect();
        groups.sort();
        groups
    }

    /// Each file whose path another entry also uses as a folder, written the same way. Written
    /// another way, it is a case clash, which a system that tells the two apart can hold.
    pub(crate) fn files_and_folders(&self) -> Vec<ArchivePath> {
        let mut spellings: BTreeMap<usize, usize> = BTreeMap::new();
        for (_, folded) in &self.prefixes {
            *spellings.entry(*folded).or_default() += 1;
        }
        self.files_used_as_folders(|folded| spellings[&folded] == 1)
    }

    /// Each file whose path another entry also uses as a folder, written any way: what no file
    /// system that folds names can hold.
    pub(crate) fn files_and_folders_folded(&self) -> Vec<ArchivePath> {
        self.files_used_as_folders(|_| true)
    }

    /// Each file whose folded path is a folder, and that `keep` keeps by that folded number, in
    /// byte order.
    fn files_used_as_folders(&self, keep: impl Fn(usize) -> bool) -> Vec<ArchivePath> {
        self.files
            .iter()
            .map(|written| self.prefixes[written - 1])
            .filter(|(_, folded)| self.folders.contains(folded) && keep(*folded))
            .map(|(prefix, _)| plain(prefix))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// The folded number of the folder holding `prefix`, if it is not at the root.
    fn parent_of(&self, prefix: &str) -> Option<usize> {
        let (parent, _) = prefix.rsplit_once('/')?;
        let mut written = 0;
        for segment in parent.split('/') {
            written = *self.written.get(&(written, segment))?;
        }
        Some(self.prefixes[written - 1].1)
    }
}

/// A prefix of an archive path, which is itself a plain path.
fn plain(prefix: &str) -> ArchivePath {
    ArchivePath::parse(prefix).expect("a prefix of an archive path ending at a segment is plain")
}
