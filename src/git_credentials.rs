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

//! Git's credential protocol for GitHub sign-in.

use std::fmt;
#[cfg(not(target_os = "wasi"))]
use std::io::{self, IsTerminal as _, Write as _};
#[cfg(not(target_os = "wasi"))]
use std::process::{Command, Stdio};

#[cfg(target_os = "wasi")]
use pak_remote::host;
#[cfg(any(target_os = "wasi", test))]
use pak_remote::host::Answer;

const GITHUB: &str = "protocol=https\nhost=github.com\n";

/// A GitHub sign-in returned by git, never shown in debug output.
pub struct Credentials {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Credentials").finish_non_exhaustive()
    }
}

/// Reads a saved credential or lets git ask in a terminal.
///
/// # Errors
/// With no login, returns how the person signs in when the program running pak said so.
pub fn fill() -> Result<Credentials, Option<String>> {
    let bytes = run("fill", &format!("{GITHUB}\n"))?;
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(Credentials::parse)
        .ok_or(None)
}

impl Credentials {
    fn parse(text: &str) -> Option<Self> {
        let mut username = None;
        let mut password = None;
        for line in text.lines().take_while(|line| !line.is_empty()) {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "username" => username = Some(value),
                "password" => password = Some(value),
                _ => {}
            }
        }
        let username = username.filter(|value| !value.is_empty())?;
        let password = password.filter(|value| !value.is_empty())?;
        if username.contains(['\r', '\0', ':']) || password.contains(['\r', '\0']) {
            return None;
        }
        Some(Self {
            username: username.to_owned(),
            password: password.to_owned(),
        })
    }

    fn description(&self) -> String {
        format!(
            "{GITHUB}username={}\npassword={}\n\n",
            self.username, self.password
        )
    }

    /// Asks git's configured helpers to save an accepted credential.
    pub fn approve(&self) {
        // Helper failures must not turn an authenticated install into a failure.
        let _ = run("approve", &self.description());
    }

    /// Asks git's configured helpers to forget a refused credential.
    pub fn reject(&self) {
        // A helper failure leaves the original authentication error as the next step.
        let _ = run("reject", &self.description());
    }
}

#[cfg(not(target_os = "wasi"))]
fn run(action: &str, description: &str) -> Result<Vec<u8>, Option<String>> {
    let can_prompt = io::stdin().is_terminal() && io::stderr().is_terminal();
    let mut command = Command::new("git");
    command
        .args(["credential", action])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(if action == "fill" && can_prompt {
            Stdio::inherit()
        } else {
            Stdio::null()
        });
    if action == "fill" && !can_prompt {
        command.env("GIT_TERMINAL_PROMPT", "0");
    }
    let mut child = command.spawn().map_err(|_| None)?;
    let written = child
        .stdin
        .take()
        .expect("stdin was piped")
        .write_all(description.as_bytes());
    // Reap the child even if it closed stdin before accepting the credential.
    let output = child.wait_with_output().map_err(|_| None)?;
    written.map_err(|_| None)?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(None)
    }
}

#[cfg(target_os = "wasi")]
fn run(action: &str, description: &str) -> Result<Vec<u8>, Option<String>> {
    let request = host_request(action, description);
    answered(host::call("git-credential", request.as_bytes()))
}

#[cfg(any(target_os = "wasi", test))]
fn host_request(action: &str, description: &str) -> String {
    format!("{action}\n{description}")
}

// A refusal's line says how the person signs in to the program running pak.
#[cfg(any(target_os = "wasi", test))]
fn answered(answer: std::io::Result<Answer>) -> Result<Vec<u8>, Option<String>> {
    match answer {
        Ok(Answer::Done(payload)) => Ok(payload),
        Ok(Answer::Refused(line)) if !line.is_empty() => Err(Some(line)),
        Ok(Answer::Refused(_)) | Err(_) => Err(None),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use pak_remote::host::Answer;

    use super::{Credentials, GITHUB, answered, host_request};

    #[test]
    fn a_refused_fill_carries_the_hosts_sign_in_step() {
        assert_eq!(
            answered(Ok(Answer::Refused(
                "sign in with the editor's GitHub login".to_owned()
            ))),
            Err(Some("sign in with the editor's GitHub login".to_owned()))
        );
        assert_eq!(answered(Ok(Answer::Refused(String::new()))), Err(None));
        assert_eq!(
            answered(Err(io::Error::from(io::ErrorKind::NotFound))),
            Err(None)
        );
        assert_eq!(
            answered(Ok(Answer::Done(b"username=octocat\n".to_vec()))),
            Ok(b"username=octocat\n".to_vec())
        );
    }

    #[test]
    fn fill_host_request_puts_the_action_before_the_github_description() {
        assert_eq!(
            host_request("fill", &format!("{GITHUB}\n")),
            "fill\nprotocol=https\nhost=github.com\n\n"
        );
    }

    #[test]
    fn fill_output_reads_user_and_password_and_ignores_extra_lines() {
        let credentials = Credentials::parse(
            "protocol=https\nhost=github.com\nunknown=ignored\nusername=octocat\npassword=secret=with=equals\n\n",
        ).expect("git supplied both credentials");
        assert_eq!(credentials.username, "octocat");
        assert_eq!(credentials.password, "secret=with=equals");
        for text in [
            "username=octocat\n",
            "username=octocat\npassword=\n",
            "password=secret\n",
            "username=\npassword=secret\n",
            "username=octocat\n\npassword=secret\n",
            "username=octocat\0\npassword=secret\n",
        ] {
            assert!(Credentials::parse(text).is_none());
        }
    }

    #[test]
    fn approve_and_reject_describe_the_same_github_credentials() {
        let credentials = Credentials {
            username: "octocat".to_owned(),
            password: "secret=with=equals".to_owned(),
        };
        assert_eq!(
            credentials.description(),
            "protocol=https\nhost=github.com\nusername=octocat\npassword=secret=with=equals\n\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_computer_build_runs_git_credential_fill_approve_and_reject() {
        use std::os::unix::fs::PermissionsExt as _;
        use std::{env, fs, process::Command};

        if env::var_os("PAK_FAKE_GIT_LOG").is_some() {
            let credentials = super::fill().expect("the fake git filled a login");
            credentials.approve();
            credentials.reject();
            return;
        }
        let folder = env::temp_dir().join(format!("pak-fake-git-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let git = folder.join("git");
        let log = folder.join("log");
        fs::write(
            &git,
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$PAK_FAKE_GIT_LOG\"\ncat >> \"$PAK_FAKE_GIT_LOG\"\nif [ \"$2\" = fill ]; then printf 'username=octocat\\npassword=secret\\n'; fi\n",
        )
        .unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:/usr/bin:/bin", folder.display());
        let name = format!(
            "{}::the_computer_build_runs_git_credential_fill_approve_and_reject",
            module_path!().split_once("::").unwrap().1
        );
        let child = Command::new(env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--test-threads=1"])
            .env("PATH", path)
            .env("PAK_FAKE_GIT_LOG", &log)
            .output()
            .unwrap();
        let logged = fs::read_to_string(&log).unwrap_or_default();
        fs::remove_dir_all(&folder).unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
        let login = format!("{GITHUB}username=octocat\npassword=secret\n\n");
        assert_eq!(
            logged,
            format!(
                "credential fill\n{GITHUB}\ncredential approve\n{login}credential reject\n{login}"
            )
        );
    }

    #[test]
    fn credentials_debug_hides_both_user_and_password() {
        let credentials = Credentials {
            username: "hidden-user".to_owned(),
            password: "hidden-password".to_owned(),
        };
        let debug = format!("{credentials:?}");
        assert!(!debug.contains("hidden-user"));
        assert!(!debug.contains("hidden-password"));
    }
}
