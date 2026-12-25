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

//! GitHub repository advertisements, commit lookup and bounded file downloads.

#[cfg(any(target_os = "wasi", test))]
use std::cell::RefCell;
#[cfg(any(target_os = "wasi", test))]
use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read};
#[cfg(not(target_os = "wasi"))]
use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use http::{HeaderMap, Uri};
use pak_core::lock::Version;
use pak_core::manifest::GithubRepo;
use pak_core::pack::ArchivePath;
use pak_core::tags::Refs;

#[cfg(target_os = "wasi")]
use crate::host::{self, Answer};

#[cfg(any(target_os = "wasi", test))]
mod browser;
#[cfg(test)]
mod tests;

#[cfg(not(target_os = "wasi"))]
type Transport = ureq::Error;

#[cfg(target_os = "wasi")]
type Transport = io::Error;

/// A GitHub request or response failure, without credentials or response bodies.
pub enum Error {
    /// The program running pak in a browser can't reach GitHub; the line it gave says why.
    Refused(String),
    /// The connection, DNS lookup or request failed.
    Connection(Transport),
    /// Reading the response failed.
    Read(io::Error),
    /// The repository or revision was not found.
    NotFound,
    /// GitHub refused authentication.
    Unauthorized,
    /// The login can't read the repository: a 403 that isn't a rate limit.
    Forbidden,
    /// GitHub asked the client to slow down.
    RateLimited,
    /// GitHub returned an unexpected HTTP status.
    Status(u16),
    /// GitHub returned malformed repository information.
    InvalidResponse,
    /// The response exceeded its byte limit.
    TooBig,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Refused(line) => line,
            Self::Connection(_) => "GitHub connection failed",
            Self::Read(_) => "GitHub response could not be read",
            Self::NotFound => "GitHub repository or revision not found",
            Self::Unauthorized => "GitHub refused authentication",
            Self::Forbidden => "GitHub refused access to the repository",
            Self::RateLimited => "GitHub is limiting requests",
            Self::Status(status) => return write!(out, "GitHub answered {status}"),
            Self::InvalidResponse => "GitHub returned unreadable repository information",
            Self::TooBig => "GitHub response is too big",
        })
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Transport errors can contain request headers, so neither formatter exposes them.
        fmt::Display::fmt(self, out)
    }
}

impl std::error::Error for Error {}

/// A client whose three base URLs are supplied by its caller.
pub struct Client {
    #[cfg(not(target_os = "wasi"))]
    agent: ureq::Agent,
    #[cfg(any(target_os = "wasi", test))]
    known: RefCell<BTreeMap<GithubRepo, Refs>>,
    #[cfg(any(target_os = "wasi", test))]
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    #[cfg_attr(
        target_os = "wasi",
        expect(dead_code, reason = "a web page may not call github.com")
    )]
    github: String,
    api: String,
    raw: String,
    token: Option<String>,
    username: String,
}

/// A path and its Git file mode in a repository tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The path relative to the repository root.
    pub path: ArchivePath,
    /// `040000`, `100644`, `100755` or `120000`.
    pub mode: u32,
    /// The entry's Git object ID, when GitHub listed it.
    pub id: Option<String>,
}

impl fmt::Debug for Client {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Client {
    /// Uses the supplied Git, API and raw file origins and optional token.
    #[must_use]
    pub fn new(github: &str, api: &str, raw: &str, token: Option<String>) -> Self {
        Self {
            #[cfg(not(target_os = "wasi"))]
            agent: ureq::Agent::new_with_config(
                ureq::Agent::config_builder()
                    .http_status_as_error(false)
                    .max_redirects(0)
                    .timeout_global(Some(Duration::from_secs(30)))
                    .user_agent(concat!("pak/", env!("CARGO_PKG_VERSION")))
                    .build(),
            ),
            #[cfg(any(target_os = "wasi", test))]
            known: RefCell::default(),
            #[cfg(any(target_os = "wasi", test))]
            files: RefCell::default(),
            github: github.trim_end_matches('/').to_owned(),
            api: api.trim_end_matches('/').to_owned(),
            raw: raw.trim_end_matches('/').to_owned(),
            token: token.filter(|token| !token.is_empty()),
            username: "x-access-token".to_owned(),
        }
    }

    /// Uses a GitHub user name and password with the supplied origins.
    #[must_use]
    pub fn with_credentials(
        github: &str,
        api: &str,
        raw: &str,
        username: String,
        password: String,
    ) -> Self {
        let mut client = Self::new(github, api, raw, Some(password));
        client.username = username;
        client
    }

    fn authorization(&self, uri: &Uri) -> Option<String> {
        authorization(uri, self.token.as_deref(), &self.username)
    }

    /// Reads the default branch, branches and peeled tags.
    ///
    /// # Errors
    /// Returns a transport, HTTP, size or malformed response error.
    pub fn refs(&self, repo: &GithubRepo) -> Result<Refs, Error> {
        #[cfg(target_os = "wasi")]
        {
            self.browser().refs(repo)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            let response = self.request(&format!(
                "{}/{repo}.git/info/refs?service=git-upload-pack",
                self.github
            ))?;
            let bytes = capped(response, 16 * 1024 * 1024)?;
            advertisement(&bytes)
        }
    }

    /// Checks that this client can read the repository, in one request.
    ///
    /// # Errors
    /// Returns [`Error::NotFound`], [`Error::Unauthorized`] or [`Error::Forbidden`] when it can't,
    /// and a transport, HTTP, size or malformed response error.
    pub fn visible(&self, repo: &GithubRepo) -> Result<(), Error> {
        #[cfg(target_os = "wasi")]
        {
            self.browser().visible(repo)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            self.refs(repo).map(drop)
        }
    }

    /// Resolves a commit prefix, returning `None` when GitHub cannot find it.
    ///
    /// # Errors
    /// Returns a transport, HTTP, size or commit response error.
    pub fn commit(&self, repo: &GithubRepo, revision: &str) -> Result<Option<String>, Error> {
        #[cfg(target_os = "wasi")]
        {
            self.browser().commit(repo, revision)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            let url = format!("{}/repos/{repo}/commits/{}", self.api, path_url(revision));
            let response = match self.request(&url) {
                Ok(response) => response,
                Err(Error::NotFound) => return Ok(None),
                Err(error) => return Err(error),
            };
            let bytes = capped(response, 1024 * 1024)?;
            commit_sha(&bytes, revision).map(Some)
        }
    }

    /// Downloads one file with a byte cap, returning `None` for a missing file.
    ///
    /// # Errors
    /// Returns a transport, HTTP or size error.
    pub fn file(
        &self,
        repo: &GithubRepo,
        commit: &str,
        path: &pak_core::pack::ArchivePath,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, Error> {
        if !full_commit(commit) {
            return Err(Error::InvalidResponse);
        }
        #[cfg(target_os = "wasi")]
        {
            self.browser().file(repo, commit, path, limit)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            let url = format!("{}/{repo}/{commit}/{}", self.raw, path_url(path.as_str()));
            let response = match self.request(&url) {
                Ok(response) => response,
                Err(Error::NotFound) => return Ok(None),
                Err(error) => return Err(error),
            };
            capped(response, limit).map(Some)
        }
    }

    /// Downloads one file [`Client::tree`] listed at the same commit; a link reads as its target
    /// path.
    ///
    /// # Errors
    /// Returns a transport, HTTP or size error.
    pub fn entry(
        &self,
        repo: &GithubRepo,
        commit: &str,
        entry: &Entry,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, Error> {
        #[cfg(target_os = "wasi")]
        {
            self.browser().entry(repo, commit, entry, limit)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            self.file(repo, commit, &entry.path, limit)
        }
    }

    /// Lists the complete tree at a commit, refusing truncated or unsafe listings.
    ///
    /// # Errors
    /// Returns a transport, HTTP, size or tree response error.
    pub fn tree(&self, repo: &GithubRepo, commit: &str) -> Result<Vec<Entry>, Error> {
        if !full_commit(commit) {
            return Err(Error::InvalidResponse);
        }
        #[cfg(target_os = "wasi")]
        {
            self.browser().tree(repo, commit)
        }
        #[cfg(not(target_os = "wasi"))]
        {
            let url = format!("{}/repos/{repo}/git/trees/{commit}?recursive=1", self.api);
            let response = self.request(&url)?;
            let bytes = capped(response, 16 * 1024 * 1024)?;
            tree_entries(&bytes)
        }
    }

    #[cfg(not(target_os = "wasi"))]
    fn request(&self, url: &str) -> Result<impl Read + use<>, Error> {
        let uri: Uri = url.parse().map_err(|_| Error::InvalidResponse)?;
        let mut request = self.agent.get(url);
        if let Some(value) = self.authorization(&uri) {
            request = request.header("Authorization", value);
        }
        let response = request.call().map_err(Error::Connection)?;
        status(response.status().as_u16(), response.headers())?;
        Ok(response.into_body().into_reader())
    }

    /// The program running pak makes each request.
    #[cfg(target_os = "wasi")]
    fn browser(&self) -> browser::Browser<'_, impl Fn(&str) -> Result<Vec<u8>, Error> + use<>> {
        browser::Browser::new(self, |request: &str| {
            match host::call("get", request.as_bytes()).map_err(Error::Connection)? {
                Answer::Refused(line) => Err(Error::Refused(line)),
                Answer::Done(payload) => Ok(payload),
            }
        })
    }
}

/// A response the program running pak gave: the status on the first line, a `name: value` line
/// for each header, an empty line, then the body.
#[cfg(any(target_os = "wasi", test))]
fn host_response(payload: &[u8]) -> Result<(u16, HeaderMap, Vec<u8>), Error> {
    let split = payload
        .windows(2)
        .position(|pair| pair == b"\n\n")
        .ok_or(Error::InvalidResponse)?;
    let head = std::str::from_utf8(&payload[..split]).map_err(|_| Error::InvalidResponse)?;
    let mut lines = head.lines();
    let code = lines
        .next()
        .and_then(|line| line.parse().ok())
        .ok_or(Error::InvalidResponse)?;
    let mut headers = HeaderMap::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(Error::InvalidResponse)?;
        let name = http::HeaderName::try_from(name.trim()).map_err(|_| Error::InvalidResponse)?;
        let value =
            http::HeaderValue::try_from(value.trim()).map_err(|_| Error::InvalidResponse)?;
        headers.insert(name, value);
    }
    Ok((code, headers, payload[split + 2..].to_vec()))
}

fn tree_entries(bytes: &[u8]) -> Result<Vec<Entry>, Error> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
    if value.get("truncated").and_then(serde_json::Value::as_bool) != Some(false) {
        return Err(Error::InvalidResponse);
    }
    let entries = value
        .get("tree")
        .and_then(serde_json::Value::as_array)
        .ok_or(Error::InvalidResponse)?;
    if entries.len() > pak_core::install::Limits::default().entries {
        return Err(Error::TooBig);
    }
    entries
        .iter()
        .map(|entry| {
            let text = |key| {
                entry
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .ok_or(Error::InvalidResponse)
            };
            let path = ArchivePath::parse(text("path")?).map_err(|_| Error::InvalidResponse)?;
            let mode = match (text("type")?, text("mode")?) {
                ("tree", "040000") => 0o040_000,
                ("blob", "100644") => 0o100_644,
                ("blob", "100755") => 0o100_755,
                ("blob", "120000") => 0o120_000,
                _ => return Err(Error::InvalidResponse),
            };
            let id = text("sha").ok().filter(|id| full_commit(id));
            Ok(Entry {
                path,
                mode,
                id: id.map(str::to_owned),
            })
        })
        .collect()
}

#[cfg(any(not(target_os = "wasi"), test))]
fn advertisement(mut bytes: &[u8]) -> Result<Refs, Error> {
    let mut refs = Refs::default();
    let mut peeled = std::collections::BTreeMap::new();
    let mut service = false;
    let mut flushed = false;
    while !bytes.is_empty() {
        let header = bytes.get(..4).ok_or(Error::InvalidResponse)?;
        if !header.iter().all(u8::is_ascii_hexdigit) {
            return Err(Error::InvalidResponse);
        }
        let header = std::str::from_utf8(header).map_err(|_| Error::InvalidResponse)?;
        let length = usize::from_str_radix(header, 16).map_err(|_| Error::InvalidResponse)?;
        if length == 0 {
            bytes = &bytes[4..];
            flushed = true;
            continue;
        }
        if length < 4 {
            return Err(Error::InvalidResponse);
        }
        let line = bytes.get(4..length).ok_or(Error::InvalidResponse)?;
        bytes = &bytes[length..];
        flushed = false;
        let line = std::str::from_utf8(line).map_err(|_| Error::InvalidResponse)?;
        let line = line.strip_suffix('\n').unwrap_or(line);
        if !service {
            if line != "# service=git-upload-pack" {
                return Err(Error::InvalidResponse);
            }
            service = true;
            continue;
        }
        let (reference, capabilities) = line.split_once('\0').unwrap_or((line, ""));
        for capability in capabilities.split_ascii_whitespace() {
            if let Some(branch) = capability.strip_prefix("symref=HEAD:refs/heads/") {
                branch.clone_into(&mut refs.default_branch);
            }
        }
        let (commit, reference) = reference.split_once(' ').ok_or(Error::InvalidResponse)?;
        if !full_commit(commit) || reference.is_empty() {
            return Err(Error::InvalidResponse);
        }
        if let Some(branch) = reference.strip_prefix("refs/heads/") {
            refs.branches.insert(branch.to_owned(), commit.to_owned());
        } else if let Some(tag) = reference.strip_prefix("refs/tags/") {
            if let Some(tag) = tag.strip_suffix("^{}") {
                peeled.insert(tag.to_owned(), commit.to_owned());
            } else {
                refs.tags.insert(tag.to_owned(), commit.to_owned());
            }
        } else if reference != "capabilities^{}" {
            refs.commits.insert(commit.to_owned());
        }
    }
    if !service || !flushed {
        return Err(Error::InvalidResponse);
    }
    refs.tags.extend(peeled);
    Ok(refs)
}

fn authorization(uri: &Uri, token: Option<&str>, username: &str) -> Option<String> {
    let token = token.filter(|token| !token.is_empty())?;
    if uri.scheme_str() != Some("https") {
        return None;
    }
    match uri.host()? {
        "github.com" => Some(format!(
            "Basic {}",
            STANDARD.encode(format!("{username}:{token}"))
        )),
        "api.github.com" | "raw.githubusercontent.com" => Some(format!("Bearer {token}")),
        _ => None,
    }
}

fn status(status: u16, headers: &HeaderMap) -> Result<(), Error> {
    match status {
        200 => Ok(()),
        401 => Err(Error::Unauthorized),
        404 => Err(Error::NotFound),
        403 | 429
            if headers.contains_key("retry-after")
                || headers
                    .get("x-ratelimit-remaining")
                    .is_some_and(|value| value == "0") =>
        {
            Err(Error::RateLimited)
        }
        403 => Err(Error::Forbidden),
        _ => Err(Error::Status(status)),
    }
}

fn capped(reader: impl Read, limit: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(Error::Read)?;
    if bytes.len() as u64 > limit {
        return Err(Error::TooBig);
    }
    Ok(bytes)
}

fn full_commit(commit: &str) -> bool {
    commit.len() == 40 && Version::is_commit(commit)
}

fn commit_sha(bytes: &[u8], revision: &str) -> Result<String, Error> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
    let commit = value
        .get("sha")
        .and_then(serde_json::Value::as_str)
        .ok_or(Error::InvalidResponse)?;
    if !full_commit(commit) || !commit.starts_with(revision) {
        return Err(Error::InvalidResponse);
    }
    Ok(commit.to_owned())
}

fn path_url(path: &str) -> String {
    use std::fmt::Write as _;

    let mut encoded = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}").expect("writing into a String cannot fail");
        }
    }
    encoded
}
