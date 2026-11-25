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

//! Errors that carry every problem a step found, not only the first.

use std::fmt;

use crate::message::{Id, Language, Message, ToMessage};

/// Every problem that stopped a step, shown one per line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problems<P> {
    problems: Vec<P>,
}

impl<P> Problems<P> {
    pub(crate) fn new(problems: Vec<P>) -> Self {
        Self { problems }
    }

    /// `Ok` when nothing was found, else every problem.
    pub(crate) fn unless_empty(problems: Vec<P>) -> Result<(), Self> {
        if problems.is_empty() {
            Ok(())
        } else {
            Err(Self::new(problems))
        }
    }

    /// The problems, in the order the step reports them.
    #[must_use]
    pub fn problems(&self) -> &[P] {
        &self.problems
    }
}

/// A step that stops at its first problem.
impl<P> From<P> for Problems<P> {
    fn from(problem: P) -> Self {
        Self::new(vec![problem])
    }
}

impl<P: ToMessage> Problems<P> {
    /// What a person reads: each problem's message once, in order, so problems that read alike
    /// show as one.
    #[must_use]
    pub fn messages(&self) -> Vec<Message> {
        let mut messages: Vec<Message> = Vec::new();
        for message in self.problems.iter().map(ToMessage::to_message) {
            if !messages.contains(&message) {
                messages.push(message);
            }
        }
        messages
    }
}

/// English, one message per line.
impl<P: ToMessage> fmt::Display for Problems<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, message) in self.messages().iter().enumerate() {
            if index > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{message}")?;
        }
        Ok(())
    }
}

impl<P: fmt::Debug + ToMessage> std::error::Error for Problems<P> {}

/// Why a step stopped, as a person reads it: a line per problem, and the next step when pak
/// knows one. The host decides how to show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The problems, one line each, in order.
    pub errors: Vec<Message>,
    /// The next step the person can take.
    pub resolve: Option<Message>,
}

impl Failure {
    /// One problem, with no next step yet.
    #[must_use]
    pub fn new(error: Message) -> Self {
        Self {
            errors: vec![error],
            resolve: None,
        }
    }

    /// The same problems, with `step` as the next step the person can take.
    #[must_use]
    pub fn resolve(mut self, step: Message) -> Self {
        self.resolve = Some(step);
        self
    }

    /// The same problems, each said to be in `place`, such as a dependency's folder.
    #[must_use]
    pub fn within(mut self, place: &str) -> Self {
        for error in &mut self.errors {
            // A slot shows only a message's own line, so its lines under it move up a level.
            let lines = error.details().to_vec();
            *error = lines.into_iter().fold(
                Message::new(Id::InFile)
                    .with("file", place)
                    .with("problem", error.clone()),
                Message::detail,
            );
        }
        self
    }

    /// The lines a command prints for it: `error:` before each problem, then `resolve:` before
    /// the next step.
    #[must_use]
    pub fn lines(&self, language: &Language) -> Vec<String> {
        let mut lines: Vec<String> = self
            .errors
            .iter()
            .map(|error| format!("error: {}", error.render(language)))
            .collect();
        if let Some(step) = &self.resolve {
            lines.push(format!("resolve: {}", step.render(language)));
        }
        lines
    }
}

/// The line a command prints for a warning; the command carries on.
#[must_use]
pub fn warning(what: &Message, language: &Language) -> String {
    format!("warning: {}", what.render(language))
}
