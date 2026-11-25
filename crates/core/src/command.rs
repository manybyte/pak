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

//! What a command line asks for: the command its arguments name and that command's options, or
//! why they name none.

use crate::message::{Id, Join, Message, Value};
use crate::problems::Failure;

/// What each command takes after its name, as its resolve lists it.
const INIT_TAKES: &[&str] = &["<name>"];
const INSTALL_TAKES: &[&str] = &[
    "--locked",
    "--allow-version-conflict",
    "--allow-fsnames",
    "<pkg>...",
    "--profile <profile>",
];
const PATH_TAKES: &[&str] = &["<pkg>", "--kind <kind>"];
const IT_TAKES: &[&str] = &[
    "--list",
    "--allow-local",
    "--allow-scripts",
    "--allow-fsnames",
];

/// The install's lock policy and explicit acceptance of version conflicts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InstallOptions {
    pub locked: bool,
    pub allow_version_conflict: bool,
    pub allow_fsnames: bool,
}

/// How `pak it` was asked to run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a command-line switch, set on its own"
)]
pub struct PackOptions {
    /// `--list`: also print every packed file.
    pub list: bool,
    /// `--allow-local`: pack even when a dependency is a `.pak` file only this machine has.
    pub allow_local: bool,
    /// `--allow-scripts`: run `prepack` without asking.
    pub allow_scripts: bool,
    /// `--allow-fsnames`: pack names that clash on macOS or Windows, or that Windows keeps for
    /// devices, with a warning for each.
    pub allow_fsnames: bool,
}

/// A command and what it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command<'a> {
    Init {
        name: Option<&'a str>,
    },
    Create {
        source: &'a str,
        path: &'a str,
    },
    Remove {
        package: &'a str,
    },
    Update {
        package: Option<&'a str>,
    },
    /// With no packages, install what `.pak.json` lists; with packages, add each first.
    Install {
        packages: Vec<&'a str>,
        profile: Option<&'a str>,
        options: InstallOptions,
    },
    Path {
        package: Option<&'a str>,
        kind: Option<&'a str>,
    },
    List,
    Outdated,
    Info {
        package: &'a str,
    },
    Why {
        package: &'a str,
    },
    Verify,
    Check,
    It(PackOptions),
    /// `pak help`, `--help` or `-h`: every command, or what the one named takes.
    Help {
        command: Option<&'a str>,
    },
}

/// The help `pak help <command>` prints for `command`, or `None` when pak has no such command.
#[must_use]
pub fn help(command: Option<&str>) -> Option<Message> {
    let id = match command {
        None => Id::Help,
        Some("init") => Id::HelpInit,
        Some("create") => Id::HelpCreate,
        Some("install") => Id::HelpInstall,
        Some("remove") => Id::HelpRemove,
        Some("update") => Id::HelpUpdate,
        Some("list") => Id::HelpList,
        Some("outdated") => Id::HelpOutdated,
        Some("info") => Id::HelpInfo,
        Some("why") => Id::HelpWhy,
        Some("path") => Id::HelpPath,
        Some("verify") => Id::HelpVerify,
        Some("check") => Id::HelpCheck,
        Some("it") => Id::HelpIt,
        Some(_) => return None,
    };
    Some(Message::new(id))
}

fn is_help(argument: &str) -> bool {
    matches!(argument, "--help" | "-h")
}

/// The command `args`, the words after `pak`, name.
///
/// # Errors
///
/// Returns no command, an unknown command or option, or a command missing what it takes, each
/// with the usage that fixes it.
pub fn parse<'a>(args: &[&'a str]) -> Result<Command<'a>, Failure> {
    match args {
        [] => Err(Failure::new(Message::new(Id::NoCommand)).resolve(Message::new(Id::Commands))),
        ["help" | "--help" | "-h"] => Ok(Command::Help { command: None }),
        ["help", command] => match help(Some(command)) {
            Some(_) => Ok(Command::Help {
                command: Some(command),
            }),
            None => Err(unknown_command(command)),
        },
        ["help", _, extra, ..] => Err(unknown_option("help", extra, &["[command]"])),
        [command, rest @ ..]
            if rest.iter().any(|a| is_help(a)) && help(Some(command)).is_some() =>
        {
            Ok(Command::Help {
                command: Some(command),
            })
        }
        ["init"] => Ok(Command::Init { name: None }),
        ["init", name] => Ok(Command::Init { name: Some(name) }),
        ["init", _, extra, ..] => Err(unknown_option("init", extra, INIT_TAKES)),
        ["create", source, path] if !source.starts_with("--") && !path.starts_with("--") => {
            Ok(Command::Create { source, path })
        }
        ["create", rest @ ..] => Err(match rest {
            [_, _, extra, ..] => unknown_option("create", extra, &["<source>", "<path>"]),
            _ => Failure::new(takes("create", &["<source>", "<path>"])),
        }),
        ["remove", package] if !package.starts_with("--") => Ok(Command::Remove { package }),
        ["remove", rest @ ..] => Err(match rest {
            [option, ..] => unknown_option("remove", option, &["<pkg>"]),
            [] => Failure::new(takes("remove", &["<pkg>"])),
        }),
        ["update"] => Ok(Command::Update { package: None }),
        ["update", package] if !package.starts_with("--") => Ok(Command::Update {
            package: Some(package),
        }),
        ["update", option, ..] => Err(unknown_option("update", option, &["[pkg]"])),
        ["install", rest @ ..] => {
            let (packages, profile, options) = install_arguments(rest)?;
            Ok(Command::Install {
                packages,
                profile,
                options,
            })
        }
        ["path", "--kind", kind] => Ok(Command::Path {
            package: None,
            kind: Some(kind),
        }),
        ["path", package] if !package.starts_with("--") => Ok(Command::Path {
            package: Some(package),
            kind: None,
        }),
        ["path", package, "--kind", kind] if !package.starts_with("--") => Ok(Command::Path {
            package: Some(package),
            kind: Some(kind),
        }),
        ["path", rest @ ..] => Err(
            match rest
                .iter()
                .find(|option| option.starts_with("--") && **option != "--kind")
            {
                Some(option) => unknown_option("path", option, PATH_TAKES),
                None => Failure::new(takes("path", PATH_TAKES)),
            },
        ),
        ["list"] => Ok(Command::List),
        ["outdated"] => Ok(Command::Outdated),
        ["info", package] if !package.starts_with("--") => Ok(Command::Info { package }),
        ["info", rest @ ..] => Err(match rest {
            [_, extra, ..] => unknown_option("info", extra, &["<pkg>"]),
            [option] => unknown_option("info", option, &["<pkg>"]),
            [] => Failure::new(takes("info", &["<pkg>"])),
        }),
        ["why", package] if !package.starts_with("--") => Ok(Command::Why { package }),
        ["why", rest @ ..] => Err(match rest {
            [_, extra, ..] => unknown_option("why", extra, &["<pkg>"]),
            [option] => unknown_option("why", option, &["<pkg>"]),
            [] => Failure::new(takes("why", &["<pkg>"])),
        }),
        ["verify"] => Ok(Command::Verify),
        ["check"] => Ok(Command::Check),
        [
            command @ ("verify" | "check" | "outdated" | "list"),
            option,
            ..,
        ] => Err(unknown_option(command, option, &[])),
        ["it", flags @ ..] => Ok(Command::It(pack_options(flags)?)),
        [command, ..] => Err(unknown_command(command)),
    }
}

/// `pak <command> isn't a command`, and the commands there are.
fn unknown_command(command: &str) -> Failure {
    Failure::new(Message::new(Id::UnknownCommand).with("command", command))
        .resolve(Message::new(Id::Commands))
}

/// `pak <command> has no option <option>`, and what the command takes.
fn unknown_option(command: &str, option: &str, options: &[&str]) -> Failure {
    Failure::new(
        Message::new(Id::UnknownOption)
            .with("command", command)
            .with("option", option),
    )
    .resolve(takes(command, options))
}

fn takes(command: &str, options: &[&str]) -> Message {
    if options.is_empty() {
        return Message::new(Id::RunCommand).with("command", command);
    }
    Message::new(Id::CommandOptions)
        .with("command", command)
        .with("options", Value::list(options.iter().copied(), Join::And))
}

/// The packages `pak install` names, and the profile `--profile` picks for them.
fn install_arguments<'a>(
    rest: &[&'a str],
) -> Result<(Vec<&'a str>, Option<&'a str>, InstallOptions), Failure> {
    let mut packages = Vec::new();
    let mut profile = None;
    let mut options = InstallOptions::default();
    let mut rest = rest.iter();
    while let Some(&argument) = rest.next() {
        match argument {
            "--locked" if !options.locked && packages.is_empty() => options.locked = true,
            "--allow-version-conflict" if !options.allow_version_conflict => {
                options.allow_version_conflict = true;
            }
            "--allow-fsnames" if !options.allow_fsnames => options.allow_fsnames = true,
            "--profile" if profile.is_none() => match rest.next() {
                Some(&picked) if !picked.starts_with("--") => profile = Some(picked),
                _ => return Err(profile_option(packages.first().copied(), None)),
            },
            option if option.starts_with("--") => {
                return Err(unknown_option("install", option, INSTALL_TAKES));
            }
            package => packages.push(package),
        }
    }
    if packages.is_empty() && profile.is_some() {
        return Err(profile_option(None, profile));
    }
    if options.locked && (!packages.is_empty() || profile.is_some()) {
        return Err(unknown_option("install", "--locked", INSTALL_TAKES));
    }
    Ok((packages, profile, options))
}

/// `--profile` without a package before it or a profile name after it, and the command with
/// what is missing left to fill in.
fn profile_option(package: Option<&str>, profile: Option<&str>) -> Failure {
    Failure::new(Message::new(Id::ProfileOption)).resolve(
        Message::new(Id::InstallProfile)
            .with("path", package.unwrap_or("<path>"))
            .with("profile", profile.unwrap_or("<profile>")),
    )
}

fn pack_options(flags: &[&str]) -> Result<PackOptions, Failure> {
    let mut options = PackOptions::default();
    for flag in flags {
        match *flag {
            "--list" => options.list = true,
            "--allow-local" => options.allow_local = true,
            "--allow-scripts" => options.allow_scripts = true,
            "--allow-fsnames" => options.allow_fsnames = true,
            other => return Err(unknown_option("it", other, IT_TAKES)),
        }
    }
    Ok(options)
}
