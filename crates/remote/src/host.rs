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

//! What pak asks of the program running it in a browser, which has no network, shell or links of
//! its own. Each call is a file under [`FOLDER`] that the program answers: pak writes the request
//! to the call's file, then reads the same file for the answer.
//!
//! # What `get` asks for
//!
//! The first line is the URL. An `authorization` line follows when pak has a login, then an
//! `accept: application/vnd.github.raw` line where noted; the program sends both as headers. These
//! are all the addresses pak requests, each one GitHub lets a web page call:
//!
//! - `https://api.github.com/repos/{owner}/{repo}`
//! - `https://api.github.com/repos/{owner}/{repo}/tags?per_page=100&page={n}`
//! - `https://api.github.com/repos/{owner}/{repo}/branches?per_page=100&page={n}`
//! - `https://api.github.com/repos/{owner}/{repo}/commits/{revision}`
//! - `https://api.github.com/repos/{owner}/{repo}/git/trees/{commit}?recursive=1`
//!
//! With a login, files come from the API, with the `accept` line:
//!
//! - `https://api.github.com/repos/{owner}/{repo}/contents/{path}?ref={commit}`
//! - `https://api.github.com/repos/{owner}/{repo}/git/blobs/{id}`
//!
//! Without one, they come from the raw host, which refuses a page's `authorization`:
//!
//! - `https://raw.githubusercontent.com/{owner}/{repo}/{commit}/{path}`
//!
//! The answer is the status on the first line, a `name: value` line for each header, an empty
//! line, then the body. pak reads `x-ratelimit-remaining` and `retry-after`.

use std::fs;
use std::io;

/// The folder the program running pak answers calls in.
pub const FOLDER: &str = "/.pak-host";

/// How the program running pak answered a call.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// It can't do this; the line says why, shown to the person as it is.
    Refused(String),
    /// It did it; what came back.
    Done(Vec<u8>),
}

/// Asks the program running pak to do `call` with `request`.
///
/// # Errors
/// Returns the error of writing the request or reading the answer, or `InvalidData` for an answer
/// that is neither refused nor done.
pub fn call(call: &str, request: &[u8]) -> io::Result<Answer> {
    let file = format!("{FOLDER}/{call}");
    fs::write(&file, request)?;
    answer(&fs::read(&file)?)
}

fn answer(bytes: &[u8]) -> io::Result<Answer> {
    if let Some(line) = bytes.strip_prefix(b"refused\n") {
        let line = String::from_utf8_lossy(line);
        return Ok(Answer::Refused(line.trim_end_matches('\n').to_owned()));
    }
    bytes
        .strip_prefix(b"done\n")
        .map(|payload| Answer::Done(payload.to_vec()))
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))
}

#[cfg(test)]
mod tests {
    use super::{Answer, answer};

    #[test]
    fn a_refusal_carries_its_line_without_the_newline() {
        assert_eq!(
            answer(b"refused\nnot here yet\n").unwrap(),
            Answer::Refused("not here yet".to_owned())
        );
    }

    #[test]
    fn a_done_answer_carries_its_bytes_as_they_are() {
        assert_eq!(
            answer(b"done\n200\n\n\x00body").unwrap(),
            Answer::Done(b"200\n\n\x00body".to_vec())
        );
    }

    #[test]
    fn any_other_answer_is_invalid() {
        assert_eq!(
            answer(b"maybe\n").unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }
}
