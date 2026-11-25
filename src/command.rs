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

//! Reads the command line and runs the command it names.

use std::env;
use std::path::PathBuf;

use pak_core::command::{self as parsed, Command};
use pak_core::message::{Id, Message, io_reason};

use crate::output::Failure;
use crate::{check, create, info, init, install, list, outdated, pack_it, path, verify, why};

/// Runs the command `args` names, in the current folder.
pub fn run(args: &[String]) -> Result<(), Failure> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match parsed::parse(&args)? {
        Command::Init { name } => init::run(&current_folder()?, name),
        Command::Create { source, path } => create::run(&current_folder()?, source, path),
        Command::Remove { package } => install::remove(&current_folder()?, package),
        Command::Update { package } => install::update(&current_folder()?, package),
        Command::Install {
            packages,
            profile,
            options,
        } => {
            if packages.is_empty() {
                install::run(&current_folder()?, options)
            } else {
                install::add(&current_folder()?, &packages, profile, options)
            }
        }
        Command::Path { package, kind } => path::run(&current_folder()?, package, kind),
        Command::List => list::run(&current_folder()?),
        Command::Outdated => outdated::run(&current_folder()?),
        Command::Info { package } => info::run(&current_folder()?, package),
        Command::Why { package } => why::run(&current_folder()?, package),
        Command::Verify => verify::run(&current_folder()?),
        Command::Check => check::run(&current_folder()?),
        Command::It(options) => pack_it::run(&current_folder()?, options),
        Command::Help { command } => {
            if let Some(help) = parsed::help(command) {
                crate::output::done(&help);
            }
            Ok(())
        }
    }
}

fn current_folder() -> Result<PathBuf, Failure> {
    let cant_read = |error: std::io::Error| {
        Failure::new(
            Message::new(Id::CantRead)
                .with("file", Message::new(Id::ThisFolder))
                .with("reason", io_reason(error.kind())),
        )
    };
    // A browser has no folder a program starts in; the program running pak names it in `PWD`.
    #[cfg(target_os = "wasi")]
    if let Some(folder) = env::var_os("PWD") {
        env::set_current_dir(folder).map_err(cant_read)?;
    }
    env::current_dir().map_err(cant_read)
}
