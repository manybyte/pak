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

use std::io::Write as _;
use std::net::TcpListener;
use std::thread;

use super::*;

fn answered(head: &str) -> (String, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port is free");
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let reply = format!("HTTP/1.1 {head}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 4096];
        let _ = stream.read(&mut request).unwrap();
        stream.write_all(reply.as_bytes()).unwrap();
    });
    let reader = Reader {
        root: None,
        authentication: RefCell::new(Authentication {
            client: Client::new(&origin, &origin, &origin, Some("test".to_owned())),
            credentials: None,
            sign_in: None,
            asked_git: false,
            approved: false,
            public: BTreeSet::new(),
        }),
        token_name: Some("GITHUB_TOKEN"),
    };
    let repo = GithubRepo::parse("manybyte/libnes").unwrap();
    let failure = reader.refs(&repo).expect_err("GitHub refused the request");
    server.join().unwrap();
    (
        failure.errors()[0].to_string(),
        failure.next_step().expect("a next step").to_string(),
    )
}

#[test]
fn a_403_without_a_rate_limit_says_the_login_has_no_access() {
    assert_eq!(
        answered("403 Forbidden"),
        (
            "the GitHub login has no access to github:manybyte/libnes".to_owned(),
            "set GITHUB_TOKEN to a token that can read the repo".to_owned(),
        )
    );
}

#[test]
fn a_403_with_no_requests_left_says_to_try_later() {
    assert_eq!(
        answered("403 Forbidden\r\nx-ratelimit-remaining: 0"),
        (
            "GitHub is limiting requests from this machine".to_owned(),
            "wait a few minutes, then run the command again".to_owned(),
        )
    );
}

#[test]
fn a_private_repo_without_a_login_names_the_hosts_sign_in_step() {
    let reader = Reader {
        root: None,
        authentication: RefCell::new(Authentication {
            client: Client::new(GITHUB, API, RAW, None),
            credentials: None,
            sign_in: Some("sign in with the editor's GitHub login".to_owned()),
            asked_git: true,
            approved: false,
            public: BTreeSet::new(),
        }),
        token_name: None,
    };
    let repo = GithubRepo::parse("manybyte/libnes").unwrap();
    let failure = reader.failure(&repo, "github:manybyte/libnes", &Error::NotFound);
    assert_eq!(
        (
            failure.errors()[0].to_string(),
            failure.next_step().expect("a next step").to_string(),
        ),
        (
            "github:manybyte/libnes not found".to_owned(),
            "check the name; if the repo is private, sign in with the editor's GitHub login"
                .to_owned(),
        )
    );
}

#[test]
fn the_hourly_limit_in_the_browser_names_the_hosts_sign_in_step() {
    let reader = Reader {
        root: None,
        authentication: RefCell::new(Authentication {
            client: Client::new(GITHUB, API, RAW, None),
            credentials: None,
            sign_in: Some("sign in with the editor's GitHub login".to_owned()),
            asked_git: true,
            approved: false,
            public: BTreeSet::new(),
        }),
        token_name: None,
    };
    let repo = GithubRepo::parse("manybyte/libnes").unwrap();
    let failure = reader.failure(&repo, "github:manybyte/libnes", &Error::RateLimited);
    assert_eq!(
        (
            failure.errors()[0].to_string(),
            failure.next_step().expect("a next step").to_string(),
        ),
        (
            "GitHub is limiting requests from this machine".to_owned(),
            "sign in with the editor's GitHub login, then run the command again".to_owned(),
        )
    );

    // The step above is known only once the browser's host was asked for a login.
    let limited: Result<Option<()>, Error> = Err(Error::RateLimited);
    for is_public in [false, true] {
        assert!(wants_login(&limited, is_public, true));
        assert!(!wants_login(&limited, is_public, false));
    }
    assert_eq!(
        limit_step(None, false, true).to_string(),
        "wait a few minutes, then run the command again"
    );
    assert_eq!(
        limit_step(None, false, false).to_string(),
        "set GITHUB_TOKEN to a GitHub token, then run the command again"
    );
}
