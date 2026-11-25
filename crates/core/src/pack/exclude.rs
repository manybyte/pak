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

//! `exclude` patterns, matched the way `.gitignore` matches them.

use globset::{GlobBuilder, GlobMatcher};

use super::Problem;

/// The compiled `exclude` patterns.
#[derive(Debug, Default)]
pub(super) struct Patterns(Vec<Pattern>);

#[derive(Debug)]
struct Pattern {
    text: String,
    matcher: GlobMatcher,
    /// Written with a `/` before its end, so it matches from the project root.
    is_anchored: bool,
    /// Written with a trailing `/`, so it matches only folders.
    is_folder: bool,
}

impl Patterns {
    pub(super) fn new(texts: &[String]) -> Result<Self, Vec<Problem>> {
        let mut patterns = Vec::new();
        let mut problems = Vec::new();
        for text in texts {
            let is_folder = text.ends_with('/');
            let body = text.trim_end_matches('/');
            let is_anchored = body.contains('/');
            let body = body.trim_start_matches('/');
            match GlobBuilder::new(body).literal_separator(true).build() {
                Ok(glob) => patterns.push(Pattern {
                    text: text.clone(),
                    matcher: glob.compile_matcher(),
                    is_anchored,
                    is_folder,
                }),
                Err(error) => problems.push(Problem::Pattern {
                    pattern: text.clone(),
                    cause: error.kind().clone(),
                }),
            }
        }
        if problems.is_empty() {
            Ok(Self(patterns))
        } else {
            Err(problems)
        }
    }

    /// The first pattern that matches the file or a folder it sits in.
    pub(super) fn matching(&self, path: &str) -> Option<String> {
        let segments: Vec<&str> = path.split('/').collect();
        self.0
            .iter()
            .find(|pattern| {
                (1..=segments.len()).any(|count| {
                    let is_file = count == segments.len();
                    if pattern.is_folder && is_file {
                        return false;
                    }
                    if pattern.is_anchored {
                        pattern.matcher.is_match(segments[..count].join("/"))
                    } else {
                        pattern.matcher.is_match(segments[count - 1])
                    }
                })
            })
            .map(|pattern| pattern.text.clone())
    }
}
