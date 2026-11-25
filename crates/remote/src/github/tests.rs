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

use std::io::{Cursor, ErrorKind};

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
