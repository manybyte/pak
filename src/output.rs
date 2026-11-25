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

//! How every command reports: one line per thing done, `warning:` lines, and failures as
//! `error:` lines with an optional `resolve:` line; and how it asks a question in the terminal.
//! The one place that picks the language a message is shown in.

use std::io::{self, IsTerminal as _};

use pak_core::message::{ENGLISH, Language, Message};
use pak_core::problems;

/// The language every line is shown in.
const LANGUAGE: &Language = &ENGLISH;

/// Why a command stopped, as the user will read it.
#[derive(Debug)]
pub struct Failure {
    errors: Vec<Message>,
    resolve: Option<Message>,
    told: Option<String>,
}

impl Failure {
    /// One problem.
    pub fn new(error: Message) -> Self {
        Self::many(vec![error])
    }

    /// Several problems found at once, each on its own `error:` line.
    pub fn many(errors: Vec<Message>) -> Self {
        Self {
            errors,
            resolve: None,
            told: None,
        }
    }

    /// What the program running pak in a browser said instead of doing a step, shown as it is.
    pub fn told(line: String) -> Self {
        Self {
            told: Some(line),
            ..Self::many(Vec::new())
        }
    }

    /// The next step the user can take.
    pub fn resolve(mut self, step: Message) -> Self {
        self.resolve = Some(step);
        self
    }

    /// The next step this failure already has, replaced by what `step` makes of it.
    pub fn resolve_with(mut self, step: impl FnOnce(Option<Message>) -> Message) -> Self {
        self.resolve = Some(step(self.resolve.take()));
        self
    }

    /// The same problems, each said to be in `place`, such as a dependency's folder.
    pub fn within(self, place: &str) -> Self {
        if self.told.is_some() {
            return self;
        }
        pak_core::problems::Failure::from(self).within(place).into()
    }
}

impl From<pak_core::problems::Failure> for Failure {
    fn from(failure: pak_core::problems::Failure) -> Self {
        Self {
            errors: failure.errors,
            resolve: failure.resolve,
            told: None,
        }
    }
}

impl From<Failure> for pak_core::problems::Failure {
    fn from(failure: Failure) -> Self {
        Self {
            errors: failure.errors,
            resolve: failure.resolve,
        }
    }
}

impl Failure {
    /// The problems, in order.
    #[cfg(test)]
    pub fn errors(&self) -> &[Message] {
        &self.errors
    }

    /// The next step, when there is one.
    #[cfg(test)]
    pub fn next_step(&self) -> Option<&Message> {
        self.resolve.as_ref()
    }
}

/// Prints a line saying what was done.
pub fn done(line: &Message) {
    println!("{}", line.render(LANGUAGE));
}

/// Prints data a command was asked for, such as a path or a checksum, as it is.
pub fn value(data: &str) {
    println!("{data}");
}

/// Prints a warning; the command carries on.
pub fn warning(what: &Message) {
    eprintln!("{}", problems::warning(what, LANGUAGE));
}

/// Asks a yes-or-no question in the terminal: `Some(true)` only for `y` or `yes`, and `None`
/// when there is no terminal to answer in.
pub fn confirm(question: &Message) -> io::Result<Option<bool>> {
    Ok(ask_text(&format!("{} [y/N]", question.render(LANGUAGE)))?.map(|answer| is_yes(&answer)))
}

/// Asks a question in the terminal and returns the answer, trimmed; `None` when there is no
/// terminal to answer in.
pub fn ask(question: &Message) -> io::Result<Option<String>> {
    ask_text(&question.render(LANGUAGE))
}

/// The question goes to stderr, so both must be the terminal: a pipe can't answer for the
/// person, nor can they answer a question sent to a log.
fn ask_text(question: &str) -> io::Result<Option<String>> {
    let stdin = io::stdin();
    if !stdin.is_terminal() || !io::stderr().is_terminal() {
        return Ok(None);
    }
    eprint!("{question} ");
    let mut answer = String::new();
    stdin.read_line(&mut answer)?;
    Ok(Some(answer.trim().to_owned()))
}

/// `y` or `yes` in any case, with the spaces around it ignored.
fn is_yes(answer: &str) -> bool {
    let answer = answer.trim();
    answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes")
}

/// Prints why the command stopped.
pub fn fail(failure: &Failure) {
    if let Some(line) = &failure.told {
        eprintln!("{line}");
        return;
    }
    let shown = pak_core::problems::Failure {
        errors: failure.errors.clone(),
        resolve: failure.resolve.clone(),
    };
    for line in shown.lines(LANGUAGE) {
        eprintln!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use pak_core::message::{Id, Message};

    use super::{Failure, LANGUAGE, is_yes};

    #[test]
    fn an_error_said_within_a_folder_keeps_its_lines_under_it() {
        let missing = Message::new(Id::FilesMissing)
            .with("count", 1_usize)
            .detail(
                Message::new(Id::MissingFile)
                    .with("path", "lib/libnes.lib")
                    .with("listed", Message::new(Id::ListedInFiles)),
            );
        let failure = Failure::new(missing).within("../libnes");
        let shown: Vec<String> = failure
            .errors()
            .iter()
            .map(|error| error.render(LANGUAGE))
            .collect();
        assert_eq!(
            shown,
            ["../libnes: 1 listed file is missing:\n  lib/libnes.lib (in \"files\")"]
        );
    }

    #[test]
    fn only_y_or_yes_approves() {
        for answer in ["y", "Y", "yes", "YES", " yes \n"] {
            assert!(is_yes(answer), "{answer:?} approves");
        }
        for answer in ["", "\n", "n", "no", "yes please", "yy"] {
            assert!(!is_yes(answer), "{answer:?} doesn't approve");
        }
    }
}
