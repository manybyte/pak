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

use std::cell::RefCell;
use std::io::{Cursor, ErrorKind};

use super::browser::Browser;
use super::*;

const ADVERTISEMENT: &[u8] = concat!(
    "001e# service=git-upload-pack\n0000",
    "006b1111111111111111111111111111111111111111 HEAD\0multi_ack symref=HEAD:refs/heads/main object-format=sha1\n",
    "003d1111111111111111111111111111111111111111 refs/heads/main\n",
    "003e2222222222222222222222222222222222222222 refs/tags/v0.1.0\n",
    "003e3333333333333333333333333333333333333333 refs/tags/v0.2.0\n",
    "00414444444444444444444444444444444444444444 refs/tags/v0.2.0^{}\n",
    "0000",
).as_bytes();

#[test]
fn advertisement_peels_tags_and_names_the_default_branch() {
    let refs = advertisement(ADVERTISEMENT).expect("a Git advertisement is readable");
    assert_eq!(refs.default_branch, "main");
    assert_eq!(
        refs.branches["main"],
        "1111111111111111111111111111111111111111"
    );
    assert_eq!(
        refs.tags["v0.1.0"],
        "2222222222222222222222222222222222222222"
    );
    assert_eq!(
        refs.tags["v0.2.0"],
        "4444444444444444444444444444444444444444"
    );
    assert_eq!(refs.tags.len(), 2);
    assert!(
        !refs
            .commits
            .contains("3333333333333333333333333333333333333333")
    );
}

#[test]
fn malformed_advertisements_are_errors_without_panics() {
    for bytes in [
        b"".as_slice(),
        b"zzzz",
        b"0003",
        b"ffffshort",
        &ADVERTISEMENT[..ADVERTISEMENT.len() - 1],
    ] {
        assert!(
            matches!(advertisement(bytes), Err(Error::InvalidResponse)),
            "accepted malformed pkt-lines: {bytes:?}"
        );
    }
}

#[test]
fn authentication_uses_the_host_and_never_plain_http() {
    for (url, expected) in [
        (
            "https://github.com/o/r",
            Some("Basic eC1hY2Nlc3MtdG9rZW46c2VjcmV0"),
        ),
        ("https://api.github.com/repos/o/r", Some("Bearer secret")),
        (
            "https://raw.githubusercontent.com/o/r/file",
            Some("Bearer secret"),
        ),
        ("http://github.com/o/r", None),
        ("http://127.0.0.1:9000/o/r", None),
        ("https://github.com.evil.example/o/r", None),
        ("https://example.com/o/r", None),
    ] {
        let uri: Uri = url.parse().unwrap();
        assert_eq!(
            authorization(&uri, Some("secret"), "x-access-token").as_deref(),
            expected,
            "{url}"
        );
        assert_eq!(authorization(&uri, None, "x-access-token"), None);
        assert_eq!(authorization(&uri, Some(""), "x-access-token"), None);
    }
}

#[test]
fn client_debug_does_not_reveal_credentials() {
    let client = Client::new(
        "https://github.com",
        "https://api.github.com",
        "https://raw.githubusercontent.com",
        Some("hidden-test-credential".to_owned()),
    );
    assert!(!format!("{client:?}").contains("hidden-test-credential"));
}

#[test]
fn statuses_distinguish_authentication_missing_repos_and_limits() {
    let headers = HeaderMap::new();
    assert!(status(200, &headers).is_ok());
    assert!(matches!(status(401, &headers), Err(Error::Unauthorized)));
    assert!(matches!(status(404, &headers), Err(Error::NotFound)));
    assert!(matches!(status(403, &headers), Err(Error::Forbidden)));
    assert!(matches!(status(429, &headers), Err(Error::Status(429))));
    assert!(matches!(status(500, &headers), Err(Error::Status(500))));
    let mut headers = HeaderMap::new();
    headers.insert("x-ratelimit-remaining", "0".parse().unwrap());
    assert!(matches!(status(403, &headers), Err(Error::RateLimited)));
    headers.clear();
    headers.insert("retry-after", "60".parse().unwrap());
    assert!(matches!(status(429, &headers), Err(Error::RateLimited)));
}

#[test]
fn downloads_stop_at_the_limit_plus_one_byte() {
    let mut reader = Cursor::new(b"01234567890123456789");
    assert!(matches!(capped(&mut reader, 4), Err(Error::TooBig)));
    assert_eq!(reader.position(), 5);
    assert_eq!(capped(Cursor::new(b"1234"), 4).unwrap(), b"1234");
    assert!(matches!(capped(&mut &b""[..], 0).unwrap().as_slice(), []));
    let broken = io::Error::new(ErrorKind::ConnectionReset, "connection reset");
    let mut broken = BrokenReader(broken);
    assert!(matches!(capped(&mut broken, 4), Err(Error::Read(_))));
}

struct BrokenReader(io::Error);

impl io::Read for BrokenReader {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(self.0.kind(), "connection reset"))
    }
}

#[test]
fn commit_responses_supply_a_matching_full_commit() {
    assert_eq!(
        commit_sha(
            br#"{"sha":"abcdef1234567890123456789012345678901234"}"#,
            "abcd"
        )
        .unwrap(),
        "abcdef1234567890123456789012345678901234"
    );
    for bytes in [
        br#"{"sha":"abcd"}"#.as_slice(),
        br#"{"sha":"ffffef1234567890123456789012345678901234"}"#,
        br#"{"sha":123}"#,
        b"not json",
    ] {
        assert!(matches!(
            commit_sha(bytes, "abcd"),
            Err(Error::InvalidResponse)
        ));
    }
}

#[test]
fn raw_paths_keep_folders_and_escape_url_characters() {
    assert_eq!(path_url("folder/a #?%.pak"), "folder/a%20%23%3F%25.pak");
}

#[test]
fn password_client_routes_authentication_and_hides_credentials() {
    let client = Client::with_credentials(
        "https://github.com",
        "https://api.github.com",
        "https://raw.githubusercontent.com",
        "octocat".to_owned(),
        "secret".to_owned(),
    );
    for (url, expected) in [
        ("https://github.com/o/r", Some("Basic b2N0b2NhdDpzZWNyZXQ=")),
        ("https://api.github.com/repos/o/r", Some("Bearer secret")),
        (
            "https://raw.githubusercontent.com/o/r/file",
            Some("Bearer secret"),
        ),
        ("http://github.com/o/r", None),
        ("https://github.com.evil.example/o/r", None),
        ("https://example.com/o/r", None),
    ] {
        let uri: Uri = url.parse().unwrap();
        assert_eq!(client.authorization(&uri).as_deref(), expected, "{url}");
    }
    let debug = format!("{client:?}");
    assert!(!debug.contains("octocat"));
    assert!(!debug.contains("secret"));
}

#[test]
fn host_responses_read_as_status_headers_and_body() {
    let (code, headers, body) =
        host_response(b"403\nx-ratelimit-remaining: 0\n\n\x00body\n\n").unwrap();
    assert_eq!(code, 403);
    assert!(matches!(status(code, &headers), Err(Error::RateLimited)));
    assert_eq!(body, b"\x00body\n\n");
    let (code, headers, _) = host_response(b"403\nx-github-request-id: 1\n\n").unwrap();
    assert!(matches!(status(code, &headers), Err(Error::Forbidden)));
    let (code, headers, body) = host_response(b"200\n\n").unwrap();
    assert_eq!((code, headers.len(), body.as_slice()), (200, 0, &b""[..]));
    for broken in [&b"200\nbody"[..], b"ok\n\n", b"200\nno colon\n\n"] {
        assert!(matches!(host_response(broken), Err(Error::InvalidResponse)));
    }
}

const HEAD: &str = "98e8ff1da1a89f93d1397a24d7413ed15421c139";
const LINK: &str = "513bc0bea80652bcd4583ea0071b5cb96d172fa0";
const REPOSITORY: &[u8] = include_bytes!("fixtures/is-number-repository.json");
const TAGS: &[u8] = include_bytes!("fixtures/is-number-tags.json");
const BRANCHES: &[u8] = include_bytes!("fixtures/is-number-branches.json");
const MANY_TAGS: [&[u8]; 2] = [
    include_bytes!("fixtures/anyhow-tags-page-1.json"),
    include_bytes!("fixtures/anyhow-tags-page-2.json"),
];

/// A program running pak that has the given answers and finds nothing else, and keeps what it
/// was asked.
struct Host<'a> {
    answers: Vec<(&'a str, &'a [u8])>,
    asked: RefCell<Vec<String>>,
}

impl<'a> Host<'a> {
    fn new(answers: Vec<(&'a str, &'a [u8])>) -> Self {
        Self {
            answers,
            asked: RefCell::default(),
        }
    }

    fn get(&self, request: &str) -> Vec<u8> {
        self.asked.borrow_mut().push(request.to_owned());
        let (url, _) = request.split_once('\n').expect("a request has a URL line");
        let answer = self.answers.iter().find(|(known, _)| *known == url);
        answer.map_or_else(not_found, |(_, body)| ok(body))
    }

    fn refs(&self, name: &str) -> Result<Refs, Error> {
        let client = page(None);
        Browser::new(&client, |request: &str| Ok(self.get(request))).refs(&repo(name))
    }
}

fn ok(body: &[u8]) -> Vec<u8> {
    [b"200\n\n", body].concat()
}

fn not_found() -> Vec<u8> {
    let body = include_bytes!("fixtures/file-not-found.json");
    [b"404\n\n", body.as_slice()].concat()
}

fn page(token: Option<&str>) -> Client {
    Client::new(
        "https://github.com",
        "https://api.github.com",
        "https://raw.githubusercontent.com",
        token.map(str::to_owned),
    )
}

fn repo(name: &str) -> GithubRepo {
    GithubRepo::parse(name).unwrap()
}

fn is_number<'a>(repository: &'a [u8], tags: &'a [u8], branches: &'a [u8]) -> Host<'a> {
    Host::new(vec![
        (
            "https://api.github.com/repos/jonschlinkert/is-number",
            repository,
        ),
        (
            "https://api.github.com/repos/jonschlinkert/is-number/tags?per_page=100&page=1",
            tags,
        ),
        (
            "https://api.github.com/repos/jonschlinkert/is-number/branches?per_page=100&page=1",
            branches,
        ),
    ])
}

/// A repo whose tags fill one page and start another.
fn anyhow(last: &[u8]) -> Host<'_> {
    Host::new(vec![
        (
            "https://api.github.com/repos/dtolnay/anyhow",
            // Only the tags matter here, so any repo's default branch and branches do.
            REPOSITORY,
        ),
        (
            "https://api.github.com/repos/dtolnay/anyhow/tags?per_page=100&page=1",
            MANY_TAGS[0],
        ),
        (
            "https://api.github.com/repos/dtolnay/anyhow/tags?per_page=100&page=2",
            last,
        ),
        (
            "https://api.github.com/repos/dtolnay/anyhow/branches?per_page=100&page=1",
            BRANCHES,
        ),
    ])
}

#[test]
fn the_api_and_git_answers_for_a_repo_read_into_the_same_refs() {
    let git = advertisement(include_bytes!("fixtures/is-number-info-refs")).unwrap();
    let api = is_number(REPOSITORY, TAGS, BRANCHES).refs("jonschlinkert/is-number");
    let api = api.unwrap_or_default();
    assert_eq!(api.default_branch, "master");
    assert_eq!(api.branches.get("master").map(String::as_str), Some(HEAD));
    assert_eq!(api.tags.get("7.0.0").map(String::as_str), Some(HEAD));
    assert_eq!(
        api.tags.get("1.0.0").map(String::as_str),
        Some("3183207ab31bb09c65ad8999c39090a3c0530526"),
        "an annotated tag reads as its commit"
    );
    assert_eq!(api.tags.len(), 11);
    assert_eq!(
        (api.default_branch, api.branches, api.tags),
        (git.default_branch, git.branches, git.tags)
    );
}

#[test]
fn a_repo_with_more_tags_than_a_page_gives_every_tag() {
    let host = anyhow(MANY_TAGS[1]);
    let refs = host.refs("dtolnay/anyhow").unwrap_or_default();
    assert_eq!(refs.tags.len(), 106);
    for (tag, commit) in [
        ("1.0.105", "c89c9b82b155f701a20eb4a9d3609ad09df5a62f"),
        ("1.0.6", "89df7afd15e001fe32f62b4109c6497ad3fc1a2a"),
        ("1.0.0", "3d65a7849c79b3faf9e731eda553cadcc98985a2"),
    ] {
        assert_eq!(refs.tags.get(tag).map(String::as_str), Some(commit));
    }
    let asked = host.asked.borrow();
    assert!(!asked.iter().any(|request| request.contains("page=3")));
}

#[test]
fn broken_api_answers_are_unreadable_and_never_half_read() {
    let changed = |body: &[u8], from: &str, to: &str| {
        let text = std::str::from_utf8(body).unwrap();
        assert!(text.contains(from), "the saved answer has no {from}");
        text.replace(from, to).into_bytes()
    };
    let lists = |body: &[u8]| {
        let mut broken = vec![
            changed(body, "\"name\":", "\"other\":"),
            changed(body, "\"commit\":", "\"other\":"),
            changed(body, "\"sha\":", "\"other\":"),
            changed(body, HEAD, &HEAD[..39]),
            b"{}".to_vec(),
            b"[null]".to_vec(),
            b"<html>".to_vec(),
        ];
        broken.extend((0..body.len()).map(|length| body[..length].to_vec()));
        broken
    };
    let mut repositories = vec![
        changed(REPOSITORY, "\"default_branch\":", "\"other\":"),
        changed(
            REPOSITORY,
            "\"default_branch\":\"master\"",
            "\"default_branch\":7",
        ),
        b"[]".to_vec(),
        b"<html>".to_vec(),
    ];
    repositories.extend((0..REPOSITORY.len()).map(|length| REPOSITORY[..length].to_vec()));

    let refuses = |host: &Host<'_>, name: &str, body: &[u8]| {
        assert!(
            matches!(host.refs(name), Err(Error::InvalidResponse)),
            "accepted {}",
            String::from_utf8_lossy(body)
        );
    };
    let name = "jonschlinkert/is-number";
    for body in &repositories {
        refuses(&is_number(body, TAGS, BRANCHES), name, body);
    }
    for body in &lists(TAGS) {
        refuses(&is_number(REPOSITORY, body, BRANCHES), name, body);
    }
    for body in &lists(BRANCHES) {
        refuses(&is_number(REPOSITORY, TAGS, body), name, body);
    }
    let last = &MANY_TAGS[1][..MANY_TAGS[1].len() / 2];
    refuses(&anyhow(last), "dtolnay/anyhow", last);
}

/// Every request the browser build can make, in the order its operations are listed here.
fn requests(token: Option<&str>) -> Vec<String> {
    let mut host = is_number(REPOSITORY, TAGS, BRANCHES);
    let signed = format!(
        "https://api.github.com/repos/jonschlinkert/is-number/contents/a%20b.pak?ref={HEAD}"
    );
    host.answers.push((&signed, b"x"));
    let client = page(token);
    let browser = Browser::new(&client, |request: &str| Ok(host.get(request)));
    let repo = repo("jonschlinkert/is-number");
    let path = ArchivePath::parse("a b.pak").unwrap();
    let entry = Entry {
        path: path.clone(),
        mode: 0o120_000,
        id: Some(LINK.to_owned()),
    };
    let _ = browser.refs(&repo);
    // The second reading of a repo's refs in one command costs nothing.
    let _ = browser.refs(&repo);
    let _ = browser.visible(&repo);
    let _ = browser.commit(&repo, "98e8ff1");
    let _ = browser.tree(&repo, HEAD);
    let _ = browser.file(&repo, HEAD, &path, 1);
    // Nor does the second reading of a file, when the first counted toward the limit.
    let _ = browser.file(&repo, HEAD, &path, 1);
    let _ = browser.entry(&repo, HEAD, &entry, 1);
    host.asked.take()
}

#[test]
fn the_browser_build_requests_only_the_documented_addresses() {
    let api = "https://api.github.com/repos/jonschlinkert/is-number";
    let raw = "https://raw.githubusercontent.com/jonschlinkert/is-number";
    let shared = [
        api.to_owned(),
        format!("{api}/tags?per_page=100&page=1"),
        format!("{api}/branches?per_page=100&page=1"),
        api.to_owned(),
        format!("{api}/commits/98e8ff1"),
        format!("{api}/git/trees/{HEAD}?recursive=1"),
    ];

    let unsigned = requests(None);
    let download = format!("{raw}/{HEAD}/a%20b.pak\n");
    let mut expected: Vec<_> = shared.iter().map(|url| format!("{url}\n")).collect();
    expected.extend([download.clone(), download.clone(), download]);
    assert_eq!(unsigned, expected);

    let signed = requests(Some("secret"));
    let login = "authorization: Bearer secret\n";
    let bytes = "accept: application/vnd.github.raw\n";
    let mut expected: Vec<_> = shared.iter().map(|url| format!("{url}\n{login}")).collect();
    expected.extend([
        format!("{api}/contents/a%20b.pak?ref={HEAD}\n{login}{bytes}"),
        format!("{api}/git/blobs/{LINK}\n{login}{bytes}"),
    ]);
    assert_eq!(signed, expected);

    for request in unsigned.iter().chain(&signed) {
        let (url, _) = request.split_once('\n').unwrap();
        let shape = url
            .replace("jonschlinkert/is-number", "{owner}/{repo}")
            .replace(HEAD, "{commit}")
            .replace(LINK, "{id}")
            .replace("98e8ff1", "{revision}")
            .replace("a%20b.pak", "{path}")
            .replace("&page=1", "&page={n}");
        assert!(
            include_str!("../host.rs").contains(&format!("`{shape}`")),
            "{shape} is not in the documented list"
        );
    }
}

#[test]
fn a_signed_download_comes_through_the_api_as_the_files_own_bytes() {
    let big: Vec<u8> = (0..=250).cycle().take(1_500_000).collect();
    let limit = big.len() as u64;
    let api = "https://api.github.com/repos/dwyl/english-words";
    let client = page(Some("secret"));
    let browser = Browser::new(&client, |request: &str| {
        let (url, headers) = request.split_once('\n').unwrap();
        let is_raw = headers.contains("accept: application/vnd.github.raw\n");
        Ok(if url == format!("{api}/contents/words.txt?ref={HEAD}") {
            if is_raw {
                ok(&big)
            } else {
                ok(include_bytes!(
                    "fixtures/file-over-1-mb-without-accept.json"
                ))
            }
        } else if url == format!("{api}/contents/link?ref={HEAD}") {
            // GitHub follows a link here and answers with the file it points to.
            ok(&big)
        } else if url == format!("{api}/git/blobs/{LINK}") && is_raw {
            ok(b"Documentation/RelNotes/2.98.0.adoc")
        } else {
            not_found()
        })
    });
    let repo = repo("dwyl/english-words");
    let file =
        |name: &str, limit| browser.file(&repo, HEAD, &ArchivePath::parse(name).unwrap(), limit);
    assert!(
        file("words.txt", limit).is_ok_and(|bytes| bytes.as_ref() == Some(&big)),
        "a file over 1 MB arrives whole"
    );
    assert!(matches!(file("words.txt", limit - 1), Err(Error::TooBig)));
    assert!(matches!(file("missing.pak", limit), Ok(None)));
    let link = Entry {
        path: ArchivePath::parse("link").unwrap(),
        mode: 0o120_000,
        id: Some(LINK.to_owned()),
    };
    assert_eq!(
        browser.entry(&repo, HEAD, &link, limit).unwrap().as_deref(),
        Some(b"Documentation/RelNotes/2.98.0.adoc".as_slice()),
        "a link reads as where it points"
    );
}
