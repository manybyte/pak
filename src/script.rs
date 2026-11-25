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

//! Runs a `.pak.json` script, only once the person running pak approves it.

use std::env;
use std::path::Path;
#[cfg(not(target_os = "wasi"))]
use std::process::Command;

use pak_core::message::{Id, Message, Value};
#[cfg(target_os = "wasi")]
use pak_remote::host::{self, Answer};

use crate::output::{self, Failure};

/// Set on every script pak runs, to the script's name. A `pak` it starts refuses
/// `--allow-scripts`, so a build can't pass approval along. A script runs as the person, so one
/// written to get around this can; approving a script approves all it runs.
const STARTED_BY: &str = "PAK_STARTED_BY_SCRIPT";

/// Runs the script `name` in the project at `root`, its output going straight to the terminal.
///
/// It runs only if `allowed` (the person typed `--allow-scripts`) or the person answers yes in
/// the terminal. Inside a script pak ran, only the terminal answer counts.
pub fn run(root: &Path, name: &str, script: &str, allowed: bool) -> Result<(), Failure> {
    let shown = escaped(script);
    // Any value counts, even one that isn't UTF-8, so the check can't be dodged by its spelling.
    let started_by = env::var_os(STARTED_BY).map(|parent| escaped(&parent.to_string_lossy()));
    match (allowed, &started_by) {
        (true, Some(parent)) => {
            return Err(Failure::new(
                Message::new(Id::ScriptCantApprove).with("parent", parent.as_str()),
            )
            .resolve(pack_yourself(root)));
        }
        (true, None) => {}
        (false, _) => approve(root, name, &shown, started_by.is_some())?,
    }
    let failed = |code: Option<i32>| {
        Failure::new(
            Message::new(Id::ScriptFailed)
                .with("script", name)
                .with(
                    "exit",
                    code.map(|code| Message::new(Id::ExitCode).with("code", code.to_string())),
                )
                .with("command", shown.as_str()),
        )
    };
    #[cfg(not(target_os = "wasi"))]
    let code = shell(script)
        .current_dir(root)
        .env(STARTED_BY, name)
        .status()
        .map_err(|_| failed(None))?
        .code();
    #[cfg(target_os = "wasi")]
    let code =
        hosted(root, name, script).map_err(|refused| refused.unwrap_or_else(|| failed(None)))?;
    match code {
        Some(0) => Ok(()),
        // No code: a signal stopped it before it finished.
        code => Err(failed(code)),
    }
}

/// Asks in the terminal; where nobody can answer, says how to approve.
fn approve(root: &Path, name: &str, shown: &str, in_script: bool) -> Result<(), Failure> {
    // The folder tells apart the scripts of projects packed one inside another.
    let question = Message::new(Id::ScriptAsk)
        .with("script", name)
        .with("folder", folder(root))
        .with("command", shown);
    match output::confirm(&question) {
        Ok(Some(true)) => Ok(()),
        Ok(Some(false)) => Err(Failure::new(
            Message::new(Id::ScriptDeclined).with("script", name),
        )),
        Ok(None) => {
            let failure = Failure::new(
                Message::new(Id::ScriptNeedsApproval)
                    .with("script", name)
                    .with("command", shown),
            );
            Err(if in_script {
                failure.resolve(pack_yourself(root))
            } else {
                failure.resolve(Message::new(Id::ApproveScript))
            })
        }
        Err(_) => Err(Failure::new(Message::new(Id::NoAnswer))),
    }
}

/// The step for a `pak` a script started, where only the person can approve.
fn pack_yourself(root: &Path) -> Message {
    Message::new(Id::PackYourself).with("folder", folder(root))
}

/// The project's folder by its own name, as the person knows it.
fn folder(root: &Path) -> Value {
    match root.file_name() {
        Some(name) => escaped(&name.to_string_lossy()).into(),
        None => Message::new(Id::ThisFolder).into(),
    }
}

/// The script as the terminal should show it: control and invisible characters escaped, so what
/// the person approves is what runs.
fn escaped(script: &str) -> String {
    let mut shown = String::with_capacity(script.len());
    for character in script.chars() {
        match character {
            '\n' => shown.push_str("\n  "),
            // Shell text, shown as written; `escape_debug` would double each backslash.
            '\\' | '"' | '\'' => shown.push(character),
            _ => shown.extend(character.escape_debug()),
        }
    }
    shown
}

#[cfg(unix)]
fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(script);
    command
}

#[cfg(windows)]
fn shell(script: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    // cmd parses its own command line; the usual argument quoting would garble the script.
    command.arg("/C").raw_arg(script);
    command
}

/// A browser has no shell, so the program running pak runs the script, given the project folder,
/// the script's name and the script on their own lines, and answers with its exit code. `None`
/// in the error: the request itself failed.
#[cfg(target_os = "wasi")]
fn hosted(root: &Path, name: &str, script: &str) -> Result<Option<i32>, Option<Failure>> {
    let request = format!("{}\n{name}\n{script}", root.display());
    match host::call("script", request.as_bytes()) {
        Ok(Answer::Refused(line)) => Err(Some(Failure::told(line))),
        Ok(Answer::Done(code)) => Ok(std::str::from_utf8(&code)
            .ok()
            .and_then(|code| code.trim().parse().ok())),
        Err(_) => Err(None),
    }
}

#[cfg(test)]
mod tests {
    use super::escaped;

    #[test]
    fn what_could_hide_part_of_a_script_is_shown_escaped() {
        assert_eq!(
            escaped("echo a\u{1b}[2K\rb\u{202e}c\u{200b}d"),
            "echo a\\u{1b}[2K\\rb\\u{202e}c\\u{200b}d"
        );
    }

    #[test]
    fn shell_text_is_shown_as_written_and_lines_are_indented() {
        assert_eq!(
            escaped("echo \"a\" 'b' \\c\nmake"),
            "echo \"a\" 'b' \\c\n  make"
        );
    }
}
