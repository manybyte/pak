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

//! `pak create`: copies a template folder exactly, then installs the new project's dependencies.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pak_core::create::{self, Source};
use pak_core::lock::Version;
use pak_core::manifest::{self, GithubRepo};
use pak_core::message::{Id, Message, io_reason};
use pak_core::pack::ArchivePath;

use crate::github::Reader;
use crate::output::{self, Failure};
use crate::save::FolderError;
use crate::{install, save};

struct Entry {
    path: PathBuf,
    contents: Contents,
    permissions: Option<fs::Permissions>,
}

enum Contents {
    Folder,
    File(PathBuf),
    Bytes(Vec<u8>),
    Link(PathBuf),
}

/// Creates a project at `path` from `source`, without replacing any occupied target.
pub fn run(root: &Path, source: &str, path: &str) -> Result<(), Failure> {
    let target = root.join(path);
    let parsed = create::source(source).map_err(|error| {
        Failure::many(error.messages()).resolve(next(
            if source.starts_with('@') {
                "github:<owner>/<repo>"
            } else {
                "<source>"
            },
            path,
        ))
    })?;
    vacant(&target, path).map_err(|failure| failure.resolve(next(source, "<new-path>")))?;
    let (entries, commit) = match parsed {
        Source::Local(folder) => {
            let folder = root.join(folder);
            if !folder.exists() {
                return Err(
                    Failure::new(Message::new(Id::NotFound).with("path", shown(source)))
                        .resolve(next("<source>", path)),
                );
            }
            if !folder.join(manifest::FILE_NAME).is_file() {
                return Err(no_manifest(source).resolve(next("<source>", path)));
            }
            let mut entries = Vec::new();
            local_entries(&folder, Path::new(""), source, &mut entries)
                .map_err(|failure| failure.resolve(next("<source>", path)))?;
            (entries, None)
        }
        Source::Github {
            repo,
            folder,
            revision,
        } => {
            let reader = Reader::new();
            let read = github_entries(&reader, &repo, folder.as_ref(), revision.as_deref(), source);
            let (entries, commit) =
                read.map_err(|failure| failure.resolve(next("<source>", path)))?;
            (entries, Some(commit))
        }
    };
    let saved = save::empty_folder(&target, |partial| {
        copy(partial, &entries, source)
            .map_err(|failure| failure.resolve(next("<source>", path)))?;
        install::run(partial, install::Options::default()).map_err(|failure| {
            failure.resolve_with(|step| match step {
                // The missing profile is fixed in the template, not in the new project.
                Some(step) if step.id() == Id::AddProfile => step.reworded(Id::AddTemplateProfile),
                _ => next("<source>", path),
            })
        })
    });
    match saved {
        Ok(()) => {}
        Err(FolderError::Filling(failure)) => return Err(failure),
        Err(FolderError::Save(error)) => save::reported(&shown(path), Err(error))
            .map_err(|failure| failure.resolve(next(source, "<new-path>")))?,
    }
    output::done(
        &Message::new(Id::Created)
            .with("path", shown(path))
            .with("source", shown(source))
            .with(
                "commit",
                commit.map(|commit| Message::new(Id::TemplateCommit).with("commit", commit)),
            ),
    );
    Ok(())
}

fn next(source: &str, path: &str) -> Message {
    Message::new(Id::CreateProject)
        .with("source", shown(source))
        .with("path", shown(path))
}

fn shown(text: &str) -> String {
    text.chars().flat_map(char::escape_debug).collect()
}

fn vacant(target: &Path, shown: &str) -> Result<(), Failure> {
    let occupied =
        || Failure::new(Message::new(Id::TemplateOccupied).with("path", self::shown(shown)));
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            let mut entries = fs::read_dir(target).map_err(|error| cant_read(shown, &error))?;
            if entries
                .next()
                .transpose()
                .map_err(|error| cant_read(shown, &error))?
                .is_some()
            {
                return Err(occupied());
            }
            Ok(())
        }
        Ok(_) => Err(occupied()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(cant_read(shown, &error)),
    }
}

fn local_entries(
    root: &Path,
    inside: &Path,
    source: &str,
    entries: &mut Vec<Entry>,
) -> Result<(), Failure> {
    for entry in fs::read_dir(root.join(inside)).map_err(|error| cant_read(source, &error))? {
        let entry = entry.map_err(|error| cant_read(source, &error))?;
        let path = inside.join(entry.file_name());
        let metadata = entry
            .path()
            .symlink_metadata()
            .map_err(|error| cant_read(source, &error))?;
        let contents = if metadata.is_dir() {
            local_entries(root, &path, source, entries)?;
            Contents::Folder
        } else if metadata.is_file() {
            Contents::File(entry.path())
        } else if metadata.file_type().is_symlink() {
            Contents::Link(fs::read_link(entry.path()).map_err(|error| cant_read(source, &error))?)
        } else {
            return Err(unsupported(source, &path));
        };
        entries.push(Entry {
            path,
            contents,
            permissions: Some(metadata.permissions()),
        });
    }
    Ok(())
}

fn github_entries(
    reader: &Reader,
    repo: &GithubRepo,
    folder: Option<&ArchivePath>,
    revision: Option<&str>,
    source: &str,
) -> Result<(Vec<Entry>, String), Failure> {
    let mut refs = reader.refs(repo)?;
    if let Some(revision) = revision.filter(|revision| Version::is_commit(revision))
        && create::commit(repo, &refs, Some(revision)).is_err()
        && let Some(commit) = reader.commit(repo, revision)?
    {
        refs.commits.insert(commit);
    }
    let commit =
        create::commit(repo, &refs, revision).map_err(|error| Failure::many(error.messages()))?;
    let prefix = folder.map_or_else(String::new, |folder| format!("{folder}/"));
    let manifest = ArchivePath::parse(&format!("{prefix}{}", manifest::FILE_NAME))
        .expect("checked folder and manifest form a safe path");
    if reader.file(repo, &commit, &manifest)?.is_none() {
        return Err(no_manifest(source));
    }
    let mut entries = Vec::new();
    let mut total = 0_u64;
    for entry in reader.tree(repo, &commit)? {
        let Some(inside) = entry
            .path
            .as_str()
            .strip_prefix(&prefix)
            .filter(|path| !path.is_empty())
        else {
            continue;
        };
        let path = PathBuf::from(inside);
        let contents = if entry.mode == 0o040_000 {
            Contents::Folder
        } else {
            let bytes = reader.file(repo, &commit, &entry.path)?.ok_or_else(|| {
                Failure::new(Message::new(Id::NotFound).with("path", format!("{source}: {inside}")))
            })?;
            total += bytes.len() as u64;
            if total > pak_core::install::Limits::default().total {
                return Err(Failure::new(
                    Message::new(Id::TooBig).with("file", shown(source)),
                ));
            }
            if entry.mode == 0o120_000 {
                let target = String::from_utf8(bytes).map_err(|_| unsupported(source, &path))?;
                Contents::Link(PathBuf::from(target))
            } else {
                Contents::Bytes(bytes)
            }
        };
        #[cfg(unix)]
        let permissions = {
            use std::os::unix::fs::PermissionsExt as _;
            Some(fs::Permissions::from_mode(if entry.mode == 0o040_000 {
                0o755
            } else {
                entry.mode & 0o777
            }))
        };
        #[cfg(not(unix))]
        let permissions = None;
        entries.push(Entry {
            path,
            contents,
            permissions,
        });
    }
    Ok((entries, commit))
}

fn copy(root: &Path, entries: &[Entry], source: &str) -> Result<(), Failure> {
    // Make every folder before any links, so no entry can write through a template link.
    for entry in entries {
        let folder = if matches!(entry.contents, Contents::Folder) {
            Some(root.join(&entry.path))
        } else {
            root.join(&entry.path).parent().map(Path::to_path_buf)
        };
        if let Some(folder) = folder {
            fs::create_dir_all(folder).map_err(|error| cant_copy(source, &entry.path, &error))?;
        }
    }
    for entry in entries {
        let target = root.join(&entry.path);
        match &entry.contents {
            Contents::Folder => continue,
            Contents::File(from) => {
                let mut input =
                    fs::File::open(from).map_err(|error| cant_copy(source, &entry.path, &error))?;
                save::create_new(&target, b"").and_then(|mut file| {
                    io::copy(&mut input, &mut file)?;
                    file.sync_all()
                })
            }
            Contents::Bytes(bytes) => {
                save::create_new(&target, bytes).and_then(|file| file.sync_all())
            }
            Contents::Link(link) => {
                if create::is_install_path(&entry.path.to_string_lossy()) {
                    return Err(unsupported(source, &entry.path));
                }
                copy_link(link, &target)
            }
        }
        .map_err(|error| cant_copy(source, &entry.path, &error))?;
    }
    for entry in entries.iter().rev() {
        if matches!(entry.contents, Contents::Folder) {
            save::flush_folder(&root.join(&entry.path))
                .map_err(|error| cant_copy(source, &entry.path, &error))?;
        }
        if !matches!(entry.contents, Contents::Link(_))
            && let Some(permissions) = &entry.permissions
        {
            fs::set_permissions(root.join(&entry.path), permissions.clone())
                .map_err(|error| cant_copy(source, &entry.path, &error))?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(link: &Path, target: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(link, target)
}

#[cfg(target_os = "wasi")]
fn copy_link(link: &Path, target: &Path) -> io::Result<()> {
    save::make_link(&link.to_string_lossy(), target)
}

#[cfg(windows)]
fn copy_link(link: &Path, target: &Path) -> io::Result<()> {
    if target
        .parent()
        .unwrap_or(Path::new("."))
        .join(link)
        .is_dir()
    {
        std::os::windows::fs::symlink_dir(link, target)
    } else {
        std::os::windows::fs::symlink_file(link, target)
    }
}

fn no_manifest(source: &str) -> Failure {
    Failure::new(Message::new(Id::TemplateManifest).with("source", shown(source)))
}

fn unsupported(source: &str, path: &Path) -> Failure {
    Failure::new(
        Message::new(Id::TemplateEntry)
            .with("source", shown(source))
            .with("path", shown(&path.to_string_lossy())),
    )
}

fn cant_copy(source: &str, path: &Path, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantSave)
            .with(
                "file",
                format!("{}: {}", shown(source), shown(&path.to_string_lossy())),
            )
            .with("reason", io_reason(error.kind())),
    )
}

fn cant_read(source: &str, error: &io::Error) -> Failure {
    Failure::new(
        Message::new(Id::CantRead)
            .with("file", shown(source))
            .with("reason", io_reason(error.kind())),
    )
}
