// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
// Co-author:      Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Shawn Bullock
// Copyright (c) 2026 Abhishek Mallepalli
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

//! GitHub as a web page may call it: every request the browser build makes, answered by the
//! program running pak. [`crate::host`] lists the addresses.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use http::Uri;
use pak_core::manifest::GithubRepo;
use pak_core::pack::ArchivePath;
use pak_core::tags::Refs;
use serde_json::Value;

use super::{
    Client, Entry, Error, capped, commit_sha, full_commit, host_response, path_url, status,
    tree_entries,
};

/// The most tags or branches GitHub puts on a page.
const PAGE: usize = 100;

/// A client whose requests go through `get`, which takes the text of the host's `get` call and
/// returns what came back.
pub(super) struct Browser<'a, G> {
    client: &'a Client,
    get: G,
}

impl<'a, G: Fn(&str) -> Result<Vec<u8>, Error>> Browser<'a, G> {
    pub(super) fn new(client: &'a Client, get: G) -> Self {
        Self { client, get }
    }

    /// Each repo is read once per client, because GitHub counts API requests by the hour.
    pub(super) fn refs(&self, repo: &GithubRepo) -> Result<Refs, Error> {
        if let Some(refs) = self.client.known.borrow().get(repo) {
            return Ok(refs.clone());
        }
        let refs = Refs {
            default_branch: self.default_branch(repo)?,
            tags: self.commits(repo, "tags")?,
            branches: self.commits(repo, "branches")?,
            // A commit no tag or branch points to is found by `commit`.
            commits: BTreeSet::new(),
        };
        let mut known = self.client.known.borrow_mut();
        known.insert(repo.clone(), refs.clone());
        Ok(refs)
    }

    pub(super) fn visible(&self, repo: &GithubRepo) -> Result<(), Error> {
        self.default_branch(repo).map(drop)
    }

    pub(super) fn commit(
        &self,
        repo: &GithubRepo,
        revision: &str,
    ) -> Result<Option<String>, Error> {
        let url = format!("{}/commits/{}", self.api(repo), path_url(revision));
        let Some(answer) = found(self.request(&url))? else {
            return Ok(None);
        };
        commit_sha(&capped(answer, 1024 * 1024)?, revision).map(Some)
    }

    pub(super) fn tree(&self, repo: &GithubRepo, commit: &str) -> Result<Vec<Entry>, Error> {
        let url = format!("{}/git/trees/{commit}?recursive=1", self.api(repo));
        tree_entries(&capped(self.request(&url)?, 16 * 1024 * 1024)?)
    }

    /// GitHub lets a page send a login only to the API, and its unsigned downloads elsewhere don't
    /// count toward the hourly limit. A signed one does, so each file is read once per client.
    pub(super) fn file(
        &self,
        repo: &GithubRepo,
        commit: &str,
        path: &ArchivePath,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, Error> {
        let path = path_url(path.as_str());
        if self.client.token.is_none() {
            let url = format!("{}/{repo}/{commit}/{path}", self.client.raw);
            return contents(self.request(&url), limit);
        }
        let url = format!("{}/contents/{path}?ref={commit}", self.api(repo));
        if let Some(bytes) = self.client.files.borrow().get(&url) {
            return capped(bytes.as_slice(), limit).map(Some);
        }
        let bytes = contents(self.download(&url), limit)?;
        if let Some(bytes) = &bytes {
            let mut files = self.client.files.borrow_mut();
            files.insert(url, bytes.clone());
        }
        Ok(bytes)
    }

    /// A signed download goes by the entry's ID, because by path the API follows a link instead
    /// of giving where it points.
    pub(super) fn entry(
        &self,
        repo: &GithubRepo,
        commit: &str,
        entry: &Entry,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, Error> {
        if self.client.token.is_none() {
            return self.file(repo, commit, &entry.path, limit);
        }
        let id = entry.id.as_deref().ok_or(Error::InvalidResponse)?;
        contents(
            self.download(&format!("{}/git/blobs/{id}", self.api(repo))),
            limit,
        )
    }

    fn api(&self, repo: &GithubRepo) -> String {
        format!("{}/repos/{repo}", self.client.api)
    }

    fn default_branch(&self, repo: &GithubRepo) -> Result<String, Error> {
        let bytes = capped(self.request(&self.api(repo))?, 1024 * 1024)?;
        let repository: Value =
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?;
        text(&repository, "default_branch").map(str::to_owned)
    }

    /// Reads every page of `list`, `tags` or `branches`, into names and their commits.
    fn commits(&self, repo: &GithubRepo, list: &str) -> Result<BTreeMap<String, String>, Error> {
        let mut commits = BTreeMap::new();
        let mut left = 16 * 1024 * 1024;
        let mut page = 1;
        loop {
            let url = format!("{}/{list}?per_page={PAGE}&page={page}", self.api(repo));
            let bytes = capped(self.request(&url)?, left)?;
            left -= bytes.len() as u64;
            let listed = page_commits(&bytes)?;
            let is_last = listed.len() < PAGE;
            commits.extend(listed);
            if is_last {
                return Ok(commits);
            }
            page += 1;
        }
    }

    fn request(&self, url: &str) -> Result<Cursor<Vec<u8>>, Error> {
        self.send(url, "")
    }

    /// Asks the API for a file's own bytes; its usual answer has none for a file over 1 MB.
    fn download(&self, url: &str) -> Result<Cursor<Vec<u8>>, Error> {
        self.send(url, "accept: application/vnd.github.raw\n")
    }

    fn send(&self, url: &str, accept: &str) -> Result<Cursor<Vec<u8>>, Error> {
        let uri: Uri = url.parse().map_err(|_| Error::InvalidResponse)?;
        let login = self
            .client
            .authorization(&uri)
            .map(|value| format!("authorization: {value}\n"))
            .unwrap_or_default();
        let answer = (self.get)(&format!("{url}\n{login}{accept}"))?;
        let (code, headers, body) = host_response(&answer)?;
        status(code, &headers)?;
        Ok(Cursor::new(body))
    }
}

fn found<T>(answer: Result<T, Error>) -> Result<Option<T>, Error> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(Error::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

fn contents(answer: Result<Cursor<Vec<u8>>, Error>, limit: u64) -> Result<Option<Vec<u8>>, Error> {
    found(answer)?
        .map(|answer| capped(answer, limit))
        .transpose()
}

fn page_commits(bytes: &[u8]) -> Result<Vec<(String, String)>, Error> {
    let page: Vec<Value> = serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
    page.iter()
        .map(|entry| {
            let commit = entry.get("commit").ok_or(Error::InvalidResponse)?;
            let commit = text(commit, "sha")?;
            if !full_commit(commit) {
                return Err(Error::InvalidResponse);
            }
            Ok((text(entry, "name")?.to_owned(), commit.to_owned()))
        })
        .collect()
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::InvalidResponse)
}
