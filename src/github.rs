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

//! The GitHub reader: repository refs and one file at a commit, from GitHub or local story fixtures.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::env;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use pak_core::install::Limits;
use pak_core::lock::Version;
use pak_core::manifest::{self, GitPin, GithubRepo, Manifest};
use pak_core::message::{Id, Message, ToMessage, io_reason};
use pak_core::pack::ArchivePath;
use pak_core::paks::Location;
use pak_core::tags::{self, Refs};

use crate::project;
use pak_remote::github::{Client, Entry, Error};

use crate::git_credentials::{self, Credentials};
use crate::output::{self, Failure};

#[cfg(test)]
mod tests;

const GITHUB: &str = "https://github.com";
const API: &str = "https://api.github.com";
const RAW: &str = "https://raw.githubusercontent.com";
/// The browser build, where GitHub's hourly limit applies and the host holds the login.
const IN_BROWSER: bool = cfg!(target_os = "wasi");

#[derive(Debug)]
struct Authentication {
    client: Client,
    credentials: Option<Credentials>,
    sign_in: Option<String>,
    asked_git: bool,
    approved: bool,
    public: BTreeSet<GithubRepo>,
}

/// The repository reader selected once for an install.
#[derive(Debug)]
pub struct Reader {
    root: Option<PathBuf>,
    authentication: RefCell<Authentication>,
    token_name: Option<&'static str>,
}

impl Reader {
    /// Uses the story fixture when configured and github.com otherwise.
    pub fn new() -> Self {
        let token = ["GITHUB_TOKEN", "GH_TOKEN"].into_iter().find_map(|name| {
            env::var(name)
                .ok()
                .filter(|token| !token.is_empty())
                .map(|token| (name, token))
        });
        let (token_name, token) =
            token.map_or((None, None), |(name, token)| (Some(name), Some(token)));
        Self {
            root: env::var_os("PAK_TEST_GITHUB").map(PathBuf::from),
            authentication: RefCell::new(Authentication {
                client: Client::new(GITHUB, API, RAW, token),
                credentials: None,
                sign_in: None,
                asked_git: false,
                approved: false,
                public: BTreeSet::new(),
            }),
            token_name,
        }
    }

    /// Reads tags, branches, the default branch and known commits.
    pub fn refs(&self, repo: &GithubRepo) -> Result<Refs, Failure> {
        if self.root.is_none() {
            return self
                .request(repo, |client| client.refs(repo).map(Some))
                .map(|refs| refs.expect("a successful refs request always returns refs"))
                .map_err(|error| self.failure(repo, &format!("github:{repo}"), &error));
        }
        let folder = self.repository(repo);
        let bytes = bytes(&folder.join("refs"), &format!("github:{repo}"))?.ok_or_else(|| {
            Failure::new(Message::new(Id::GithubNotFound).with("repo", repo.to_string()))
        })?;
        let invalid =
            || Failure::new(Message::new(Id::GithubInvalidRefs).with("repo", repo.to_string()));
        let text = std::str::from_utf8(&bytes).map_err(|_| invalid())?;
        let mut refs = Refs::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let parts: Vec<_> = line.split_whitespace().collect();
            let [reference, commit] = parts.as_slice() else {
                return Err(invalid());
            };
            if *reference == "default" {
                (*commit).clone_into(&mut refs.default_branch);
            } else {
                if !Version::is_commit(commit) {
                    return Err(invalid());
                }
                if let Some(branch) = reference.strip_prefix("refs/heads/") {
                    refs.branches
                        .insert(branch.to_owned(), (*commit).to_owned());
                } else {
                    let tag = reference.strip_prefix("refs/tags/").unwrap_or(reference);
                    refs.tags.insert(tag.to_owned(), (*commit).to_owned());
                }
            }
        }
        // The fixture format names its default branch without a refs/heads prefix.
        if let Some(commit) = refs.tags.remove(&refs.default_branch) {
            refs.branches.insert(refs.default_branch.clone(), commit);
        }
        for entry in
            fs::read_dir(&folder).map_err(|error| cant_read(&format!("github:{repo}"), &error))?
        {
            let entry = entry.map_err(|error| cant_read(&format!("github:{repo}"), &error))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if Version::is_commit(&name) && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                refs.commits.insert(name);
            }
        }
        Ok(refs)
    }

    /// Selects one revision and keeps the advertised versions for inspection.
    pub fn select(
        &self,
        repo: &GithubRepo,
        pin: Option<&GitPin>,
    ) -> Result<(Location, Refs), Failure> {
        let mut refs = self.refs(repo)?;
        if let Some(GitPin::Rev(revision)) = pin
            && Version::is_commit(revision)
            && pak_core::info::github(repo, &refs, pin).is_err()
            && let Some(commit) = self.commit(repo, revision)?
        {
            refs.commits.insert(commit);
        }
        let location = pak_core::info::github(repo, &refs, pin).map_err(|error| {
            let step = error
                .problems()
                .iter()
                .find_map(|problem| match problem {
                    pak_core::outdated::Problem::Version(problem) => problem.resolve(),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    Message::new(Id::InspectPackage).with("package", format!("github:{repo}"))
                });
            Failure::many(error.messages()).resolve(step)
        })?;
        Ok((location, refs))
    }

    /// Reads and validates the root manifest at the selected repository revision.
    pub fn manifest(&self, location: &Location) -> Result<Manifest, Failure> {
        let Location::Github {
            repo,
            rev,
            reference,
            is_tag,
            ..
        } = location
        else {
            unreachable!("repository manifests use a GitHub location")
        };
        let file =
            ArchivePath::parse(manifest::FILE_NAME).expect("the manifest has a plain filename");
        let bytes = self
            .file(repo, rev.as_str(), &file)?
            .ok_or_else(|| missing(location, file.as_str()))?;
        let shown = format!("github:{repo} at {rev}: {file}");
        let text = std::str::from_utf8(&bytes)
            .map_err(|_| Failure::new(Message::new(Id::Damaged).with("file", shown.as_str())))?;
        let parsed =
            manifest::parse(text).map_err(|error| project::manifest_failure(&error, &shown))?;
        for warning in &parsed.warnings {
            output::warning(
                &Message::new(Id::InFile)
                    .with("file", shown.as_str())
                    .with("problem", warning.to_message()),
            );
        }
        let manifest = parsed.manifest;
        let (Some(name), Some(version)) = (&manifest.name, &manifest.version) else {
            return Err(Failure::new(
                Message::new(Id::NeedsNameVersion).with("file", shown),
            ));
        };
        if *is_tag {
            tags::check_tag(name, reference, version).map_err(|error| {
                Failure::many(error.messages()).resolve(Message::new(Id::TagMustMatch))
            })?;
        }
        Ok(manifest)
    }

    /// Looks up a commit pin that the advertised refs could not resolve.
    pub fn commit(&self, repo: &GithubRepo, revision: &str) -> Result<Option<String>, Failure> {
        if self.root.is_some() {
            return Ok(None);
        }
        self.request(repo, |client| client.commit(repo, revision))
            .map_err(|error| self.failure(repo, &format!("github:{repo}"), &error))
    }

    /// Reads one root-relative file at a commit, returning `None` when it isn't there.
    pub fn file(
        &self,
        repo: &GithubRepo,
        commit: &str,
        file: &ArchivePath,
    ) -> Result<Option<Vec<u8>>, Failure> {
        if !Version::is_commit(commit) {
            return Err(Failure::new(
                Message::new(Id::GithubInvalidRefs).with("repo", repo.to_string()),
            ));
        }
        let shown = format!("github:{repo} at {commit}: {file}");
        if self.root.is_none() {
            return self
                .request(repo, |client| {
                    client.file(repo, commit, file, Limits::default().package)
                })
                .map_err(|error| self.failure(repo, &shown, &error));
        }
        let path = self.repository(repo).join(commit).join(file.as_str());
        bytes(&path, &shown)
    }

    /// Reads one file [`Reader::tree`] listed at the same commit; a link reads as its target path.
    pub fn entry(
        &self,
        repo: &GithubRepo,
        commit: &str,
        entry: &Entry,
    ) -> Result<Option<Vec<u8>>, Failure> {
        if self.root.is_some() {
            return self.file(repo, commit, &entry.path);
        }
        self.request(repo, |client| {
            client.entry(repo, commit, entry, Limits::default().package)
        })
        .map_err(|error| {
            let shown = format!("github:{repo} at {commit}: {}", entry.path);
            self.failure(repo, &shown, &error)
        })
    }

    /// Lists every path at a commit through the selected GitHub backend.
    pub fn tree(&self, repo: &GithubRepo, commit: &str) -> Result<Vec<Entry>, Failure> {
        if !Version::is_commit(commit) {
            return Err(Failure::new(
                Message::new(Id::GithubInvalidRefs).with("repo", repo.to_string()),
            ));
        }
        if self.root.is_none() {
            return self
                .request(repo, |client| client.tree(repo, commit).map(Some))
                .map(|entries| entries.expect("a successful tree request returns entries"))
                .map_err(|error| self.failure(repo, &format!("github:{repo}"), &error));
        }
        let root = self.repository(repo).join(commit);
        let mut entries = Vec::new();
        fixture_tree(
            &root,
            Path::new(""),
            &format!("github:{repo}"),
            &mut entries,
        )?;
        Ok(entries)
    }

    fn request<T>(
        &self,
        repo: &GithubRepo,
        request: impl Fn(&Client) -> Result<Option<T>, Error>,
    ) -> Result<Option<T>, Error> {
        let mut authentication = self.authentication.borrow_mut();
        let mut result = request(&authentication.client);
        if self.token_name.is_none()
            && !authentication.asked_git
            && !authentication.public.contains(repo)
            && matches!(result, Ok(None))
        {
            // A missing file or commit in a public repo must never ask for sign-in.
            match authentication.client.visible(repo) {
                Ok(()) => {
                    authentication.public.insert(repo.clone());
                }
                // Past the limit nothing says whether the repo is private, but a login can.
                Err(Error::RateLimited) if IN_BROWSER => result = Err(Error::RateLimited),
                Err(Error::NotFound | Error::Unauthorized | Error::Forbidden) => {}
                Err(_) => return result,
            }
        }
        if self.token_name.is_none()
            && !authentication.asked_git
            && wants_login(&result, authentication.public.contains(repo), IN_BROWSER)
        {
            authentication.asked_git = true;
            match git_credentials::fill() {
                Ok(credentials) => {
                    authentication.client = Client::with_credentials(
                        GITHUB,
                        API,
                        RAW,
                        credentials.username.clone(),
                        credentials.password.clone(),
                    );
                    authentication.credentials = Some(credentials);
                    result = request(&authentication.client);
                }
                Err(sign_in) => authentication.sign_in = sign_in,
            }
        }
        if self.token_name.is_none()
            && authentication.credentials.is_none()
            && matches!(result, Ok(Some(_)))
        {
            authentication.public.insert(repo.clone());
        }
        if let Some(credentials) = &authentication.credentials {
            match &result {
                Ok(Some(_)) if !authentication.approved => {
                    credentials.approve();
                    authentication.approved = true;
                }
                Err(Error::Unauthorized) => credentials.reject(),
                _ => {}
            }
        }
        result
    }

    fn repository(&self, repo: &GithubRepo) -> PathBuf {
        self.root
            .as_ref()
            .expect("the fixture backend was selected")
            .join(repo.owner())
            .join(repo.name())
    }

    fn failure(&self, repo: &GithubRepo, shown: &str, error: &Error) -> Failure {
        let token = self.token_name.unwrap_or("GITHUB_TOKEN");
        let authentication = self.authentication.borrow();
        let user = authentication
            .credentials
            .as_ref()
            .map(|credentials| credentials.username.escape_debug().to_string());
        let (error, step) = match error {
            Error::Refused(line) => return Failure::told(line.clone()),
            Error::Connection(_) | Error::Read(_) => {
                (Message::new(Id::GithubConnection), Id::CheckConnection)
            }
            Error::NotFound | Error::Unauthorized | Error::Forbidden
                if self.token_name.is_none() && user.is_none() =>
            {
                let error = Message::new(Id::GithubNotFound).with("repo", repo.to_string());
                if let Some(sign_in) = &authentication.sign_in {
                    return Failure::new(error).resolve(
                        Message::new(Id::GithubCheckNameSignIn).with("sign_in", sign_in.as_str()),
                    );
                }
                (error, Id::GithubCheckName)
            }
            Error::NotFound => (
                Message::new(Id::GithubNotFound).with("repo", repo.to_string()),
                if user.is_some() {
                    Id::GithubCheckUser
                } else {
                    Id::GithubCheckToken
                },
            ),
            Error::Unauthorized if user.is_some() => (
                Message::new(Id::GithubPasswordRefused)
                    .with("user", user.as_deref().unwrap_or_default()),
                Id::GithubEnterToken,
            ),
            Error::Unauthorized => (
                Message::new(Id::GithubUnauthorized).with("token", token),
                Id::GithubReplaceToken,
            ),
            Error::Forbidden => (
                Message::new(Id::GithubNoAccess).with("repo", repo.to_string()),
                if user.is_some() {
                    Id::GithubNoAccessSignIn
                } else {
                    Id::GithubNoAccessToken
                },
            ),
            Error::RateLimited => {
                return Failure::new(Message::new(Id::GithubRateLimited)).resolve(limit_step(
                    authentication.sign_in.as_deref(),
                    self.token_name.is_some() || user.is_some(),
                    IN_BROWSER,
                ));
            }
            Error::Status(status) => (
                Message::new(Id::GithubStatus)
                    .with("repo", repo.to_string())
                    .with("status", u64::from(*status)),
                Id::GithubTryLater,
            ),
            Error::InvalidResponse => (
                Message::new(Id::GithubInvalidRefs).with("repo", repo.to_string()),
                Id::GithubTryLater,
            ),
            Error::TooBig => return Failure::new(Message::new(Id::TooBig).with("file", shown)),
        };
        Failure::new(error).resolve(
            Message::new(step)
                .with("token", token)
                .with("user", user.unwrap_or_default()),
        )
    }
}

/// Whether a login could change the result: a repo not known to be public can be private, and the
/// browser's host may hold a login that raises GitHub's hourly limit.
fn wants_login<T>(result: &Result<Option<T>, Error>, is_public: bool, in_browser: bool) -> bool {
    match result {
        Err(Error::Unauthorized | Error::NotFound | Error::Forbidden) | Ok(None) => !is_public,
        Err(Error::RateLimited) => in_browser,
        _ => false,
    }
}

/// The step past GitHub's hourly limit; nobody can set `GITHUB_TOKEN` in a browser.
fn limit_step(sign_in: Option<&str>, has_login: bool, in_browser: bool) -> Message {
    match sign_in {
        Some(sign_in) if !has_login => Message::new(Id::GithubLimitSignIn).with("sign_in", sign_in),
        _ if has_login || in_browser => Message::new(Id::GithubWait),
        _ => Message::new(Id::GithubSetToken),
    }
}

fn fixture_tree(
    root: &Path,
    inside: &Path,
    shown: &str,
    entries: &mut Vec<Entry>,
) -> Result<(), Failure> {
    for entry in fs::read_dir(root.join(inside)).map_err(|error| cant_read(shown, &error))? {
        let entry = entry.map_err(|error| cant_read(shown, &error))?;
        let path = inside.join(entry.file_name());
        let path = ArchivePath::parse(&path.to_string_lossy().replace('\\', "/"))
            .map_err(|_| Failure::new(Message::new(Id::DamagedOrUnsafe).with("file", shown)))?;
        let metadata = entry
            .path()
            .symlink_metadata()
            .map_err(|error| cant_read(shown, &error))?;
        let mode = if metadata.is_dir() {
            0o040_000
        } else if metadata.file_type().is_symlink() {
            0o120_000
        } else if metadata.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                if metadata.permissions().mode() & 0o111 == 0 {
                    0o100_644
                } else {
                    0o100_755
                }
            }
            #[cfg(not(unix))]
            {
                0o100_644
            }
        } else {
            return Err(Failure::new(
                Message::new(Id::DamagedOrUnsafe).with("file", shown),
            ));
        };
        if metadata.is_dir() {
            fixture_tree(root, Path::new(path.as_str()), shown, entries)?;
        }
        entries.push(Entry {
            path,
            mode,
            id: None,
        });
    }
    Ok(())
}

/// Names a missing file at the selected repository revision.
pub fn missing(location: &Location, file: &str) -> Failure {
    let Location::Github {
        repo,
        reference,
        is_tag,
        ..
    } = location
    else {
        unreachable!("only GitHub files are fetched")
    };
    Failure::new(
        Message::new(Id::GithubMissingFile)
            .with("repo", repo.to_string())
            .with("file", file)
            .with(
                "reference",
                if *is_tag {
                    format!("tag {reference}")
                } else {
                    reference.clone()
                },
            ),
    )
}

fn bytes(path: &Path, shown: &str) -> Result<Option<Vec<u8>>, Failure> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(cant_read(shown, &error)),
    };
    let limit = Limits::default().package;
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| cant_read(shown, &error))?;
    if bytes.len() as u64 > limit {
        return Err(Failure::new(Message::new(Id::TooBig).with("file", shown)));
    }
    Ok(Some(bytes))
}

fn cant_read(shown: &str, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", shown)
            .with("reason", io_reason(error.kind())),
    )
}
