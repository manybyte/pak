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

//! Saving a file or a folder whole or not at all.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use pak_core::message::{Id, Message, io_reason};

use crate::output::{self, Failure};

/// Why a save didn't fully happen.
#[derive(Debug)]
pub enum SaveError {
    /// Nothing changed: the old file, if any, is still in place.
    Failed(io::Error),
    /// The new file is in place, but the folder wasn't flushed, so a power cut could still lose it.
    Unflushed(io::Error),
}

/// Why a save of a folder didn't fully happen.
#[derive(Debug)]
pub enum FolderError<E> {
    /// Filling the new folder failed; the old folder, if any, is still in place.
    Filling(E),
    /// The save itself failed or wasn't flushed, as for a file.
    Save(SaveError),
}

/// A file or folder [`fill`] couldn't make, and why.
#[derive(Debug)]
pub struct FillError {
    pub path: PathBuf,
    pub source: io::Error,
}

pub use pak_core::pack::partial_name;

/// Restores the named root-relative paths when an operation fails, without following links.
/// Regular files may be hard-linked, so `change` must replace files rather than edit them in place.
/// This rolls back returned errors, not process termination or a power cut.
pub fn transaction<T>(
    root: &Path,
    paths: &[&str],
    change: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    let mut attempt = 0_u64;
    let snapshot = loop {
        let path = root.join(format!(".pak-transaction-{}-{attempt}", process_id()));
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => attempt += 1,
            Err(error) => return Err(Failure::new(transaction_problem(&path, &error))),
        }
    };
    for (index, path) in paths.iter().enumerate() {
        let original = root.join(path);
        let copied = exists(&original).and_then(|present| {
            if present {
                snapshot_path(&original, &snapshot.join(index.to_string()))
            } else {
                Ok(())
            }
        });
        if let Err(error) = copied {
            remove_folder(&snapshot)
                .map_err(|error| Failure::new(transaction_problem(&snapshot, &error)))?;
            return Err(Failure::new(transaction_problem(&original, &error)));
        }
    }
    let result = change();
    if result.is_err() {
        let mut problems = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let original = root.join(path);
            let saved = snapshot.join(index.to_string());
            let restored = remove_path(&original).and_then(|()| {
                if exists(&saved)? {
                    fs::rename(&saved, &original)?;
                }
                Ok(())
            });
            if let Err(error) = restored {
                problems.push(transaction_problem(&original, &error).with(
                    "file",
                    format!("{} (backup: {})", original.display(), snapshot.display()),
                ));
            }
        }
        if !problems.is_empty() {
            return Err(Failure::many(problems));
        }
    }
    if let Err(error) = remove_folder(&snapshot) {
        output::warning(
            &Message::new(Id::CantRemove)
                .with("file", snapshot.display().to_string())
                .with("reason", io_reason(error.kind())),
        );
    }
    result
}

fn transaction_problem(path: &Path, error: &io::Error) -> Message {
    Message::new(Id::CantSave)
        .with("file", path.display().to_string())
        .with("reason", io_reason(error.kind()))
}

fn snapshot_path(source: &Path, target: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    let kind = metadata.file_type();
    if kind.is_symlink() {
        let destination = fs::read_link(source)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(destination, target)?;
        #[cfg(target_os = "wasi")]
        make_link(&destination.to_string_lossy(), target)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt as _;

            if metadata.file_attributes() & 0x10 != 0 {
                let parent = source.parent().unwrap_or(Path::new("."));
                junction::create(std::path::absolute(parent.join(destination))?, target)?;
            } else {
                std::os::windows::fs::symlink_file(destination, target)?;
            }
        }
    } else if kind.is_dir() {
        fs::create_dir(target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            snapshot_path(&entry.path(), &target.join(entry.file_name()))?;
        }
        restore_permissions(target, &metadata)?;
    } else if kind.is_file() {
        if fs::hard_link(source, target).is_err() {
            fs::copy(source, target)?;
            restore_permissions(target, &metadata)?;
        }
    } else {
        return Err(io::Error::from(io::ErrorKind::Unsupported));
    }
    Ok(())
}

/// A browser's storage has no file modes, so there is nothing to give back there.
#[cfg_attr(
    target_os = "wasi",
    expect(
        clippy::unnecessary_wraps,
        reason = "same signature as the file-mode restore"
    )
)]
fn restore_permissions(target: &Path, metadata: &fs::Metadata) -> io::Result<()> {
    #[cfg(target_os = "wasi")]
    {
        let _ = (target, metadata);
        Ok(())
    }
    #[cfg(not(target_os = "wasi"))]
    fs::set_permissions(target, metadata.permissions())
}

fn remove_path(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => remove_link(path),
        Ok(metadata) if metadata.is_dir() => remove_folder(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Saves `bytes` at `path` so the path holds the old file or the new one, never part of one.
///
/// The bytes go to a partial file beside the target, flushed to disk, then renamed over it; the
/// rename is the commit point.
pub fn whole(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let partial = fresh_partial(path)?;
    if let Err(error) = write_new(&partial, bytes).and_then(|()| fs::rename(&partial, path)) {
        // The save already failed; that error is the one worth reporting.
        let _ = fs::remove_file(&partial);
        return Err(SaveError::Failed(error));
    }
    sync_folder(path).map_err(SaveError::Unflushed)
}

/// Saves `bytes` at `path` like [`whole`], but only where nothing is there yet: when something
/// is, it fails with [`io::ErrorKind::AlreadyExists`] and changes nothing.
///
/// The partial file is given `path` as a second name, the commit point. The system refuses a
/// name that is taken, so a file made there meanwhile is never replaced.
pub fn whole_new(path: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let partial = fresh_partial(path)?;
    let saved = write_new(&partial, bytes).and_then(|()| match fs::hard_link(&partial, path) {
        // FAT and exFAT have no hard links, and systems report that with different errors. A
        // rename once the name is seen free still saves whole, and replaces only a file made in
        // the moment between the two steps.
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
            match fs::symlink_metadata(path) {
                Ok(_) => Err(io::Error::from(io::ErrorKind::AlreadyExists)),
                Err(missing) if missing.kind() == io::ErrorKind::NotFound => {
                    fs::rename(&partial, path)
                }
                Err(other) => Err(other),
            }
        }
        linked => linked,
    });
    // Saved or not, the partial name is no longer needed; one left behind is cleared by the
    // next save of this file.
    let _ = fs::remove_file(&partial);
    saved.map_err(SaveError::Failed)?;
    sync_folder(path).map_err(SaveError::Unflushed)
}

/// Saves a folder at `folder` so the path holds the old folder or the new one, never part of one:
/// `fill` writes the new folder's contents, each flushed, into the empty partial folder it is
/// given.
///
/// The old folder is moved aside and the partial one renamed into place, the commit point; on
/// Unix `rename(2)` makes the second rename atomic, as nothing is at the name between the two. A
/// crash between them leaves only the copy aside, which the next save of this folder puts back
/// before anything else.
pub fn whole_folder<E>(
    folder: &Path,
    fill: impl FnOnce(&Path) -> Result<(), E>,
) -> Result<(), FolderError<E>> {
    let failed = |error| FolderError::Save(SaveError::Failed(error));
    let name = folder
        .file_name()
        .ok_or_else(|| {
            failed(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no folder name",
            ))
        })?
        .to_string_lossy();
    let partial = folder.with_file_name(partial_name(&name));
    let aside = folder.with_file_name(format!(".{name}.old"));
    if let Some(owner) = folder.parent() {
        create_folders(owner).map_err(failed)?;
    }
    if !exists(folder).map_err(failed)? && exists(&aside).map_err(failed)? {
        fs::rename(&aside, folder).map_err(failed)?;
    }
    // What a killed run left there is this save's own work, never the person's.
    remove_folder(&partial).map_err(failed)?;
    remove_folder(&aside).map_err(failed)?;
    fs::create_dir(&partial).map_err(failed)?;
    if let Err(error) = fill(&partial) {
        // The save already failed; that error is the one worth reporting.
        let _ = remove_folder(&partial);
        return Err(FolderError::Filling(error));
    }
    if let Err(error) = flush_folder(&partial).and_then(|()| swap(folder, &partial, &aside)) {
        // As above: the failed step is the error worth reporting.
        let _ = remove_folder(&partial);
        return Err(failed(error));
    }
    sync_folder(folder).map_err(|error| FolderError::Save(SaveError::Unflushed(error)))?;
    // The new folder is in place; the old one, if it can't go now, goes at the next save.
    let _ = remove_folder(&aside);
    Ok(())
}

/// Fills a unique sibling, then publishes it only over an absent or empty real folder.
/// Filling failures remove only this call's temporary folder and newly made parents.
pub fn empty_folder<E>(
    folder: &Path,
    fill: impl FnOnce(&Path) -> Result<(), E>,
) -> Result<(), FolderError<E>> {
    let failed = |error| FolderError::Save(SaveError::Failed(error));
    let name = folder
        .file_name()
        .ok_or_else(|| failed(io::Error::from(io::ErrorKind::InvalidInput)))?;
    let parent = folder.parent().unwrap_or(Path::new("."));
    let mut parents = NewParents(Vec::new());
    for above in parent.ancestors() {
        if above.as_os_str().is_empty() || exists(above).map_err(failed)? {
            break;
        }
        parents.0.push(above.to_path_buf());
    }
    create_folders(parent).map_err(failed)?;
    let mut attempt = 0_u64;
    let partial = loop {
        let path = parent.join(format!(
            ".{}.create-{}-{attempt}",
            name.to_string_lossy(),
            process_id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => break NewFolder(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => attempt += 1,
            Err(error) => return Err(failed(error)),
        }
    };
    fill(&partial.0).map_err(FolderError::Filling)?;
    flush_folder(&partial.0).map_err(failed)?;
    match fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            if fs::read_dir(folder)
                .map_err(failed)?
                .next()
                .transpose()
                .map_err(failed)?
                .is_some()
            {
                return Err(failed(io::Error::from(io::ErrorKind::AlreadyExists)));
            }
        }
        Ok(_) => return Err(failed(io::Error::from(io::ErrorKind::AlreadyExists))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(failed(error)),
    }
    // Unix rename refuses to replace a nonempty folder, including one filled meanwhile.
    #[cfg(windows)]
    let removed_empty = match fs::remove_dir(folder) {
        Ok(()) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(failed(error)),
    };
    if let Err(error) = fs::rename(&partial.0, folder) {
        #[cfg(windows)]
        if removed_empty {
            // Restore the empty target when the publish itself failed.
            let _ = fs::create_dir(folder);
        }
        return Err(failed(error));
    }
    parents.0.clear();
    sync_folder(folder).map_err(|error| FolderError::Save(SaveError::Unflushed(error)))
}

struct NewFolder(PathBuf);

impl Drop for NewFolder {
    fn drop(&mut self) {
        // A failed fill must not leave a partially installed project behind.
        let _ = remove_folder(&self.0);
    }
}

struct NewParents(Vec<PathBuf>);

impl Drop for NewParents {
    fn drop(&mut self) {
        for parent in &self.0 {
            // Remove only still-empty parents this call created, deepest first.
            let _ = fs::remove_dir(parent);
        }
    }
}

/// Saves a link at `path` to `target`, a path relative to the folder `path` is in, so the path
/// holds the old link or the new one: the link is made at the partial name beside it, then
/// renamed over it, the commit point. The folders above it are made when missing.
pub fn link(path: &Path, target: &str) -> Result<(), SaveError> {
    if let Some(folder) = path.parent() {
        create_folders(folder).map_err(SaveError::Failed)?;
    }
    // Zipping or copying a project can turn the link into a real folder, which a rename can't
    // replace; it holds only a copy of the package's files, so it goes.
    if fs::symlink_metadata(path).is_ok_and(|found| found.is_dir()) {
        remove_folder(path).map_err(SaveError::Failed)?;
    }
    let partial = fresh_partial(path)?;
    if let Err(error) = make_link(target, &partial).and_then(|()| fs::rename(&partial, path)) {
        // The save already failed; that error is the one worth reporting.
        let _ = remove_link(&partial);
        return Err(SaveError::Failed(error));
    }
    sync_folder(path).map_err(SaveError::Unflushed)
}

/// Makes a symbolic link at `path` to `target`, relative to the folder `path` is in.
#[cfg(unix)]
pub fn make_link(target: &str, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, path)
}

/// A directory junction, as the spec says, since any user can make one, where a symbolic link
/// needs an administrator or developer mode. A junction holds an absolute target, so `target`
/// is read from the folder `path` is in. Untested on Windows.
#[cfg(windows)]
fn make_link(target: &str, path: &Path) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    junction::create(std::path::absolute(folder)?.join(target), path)
}

/// Makes a symbolic link at `path` to `target`, relative to the folder `path` is in. The host
/// running pak keeps it as a link, as a disk does. `soft_link` is the stable call that reaches
/// wasi's `path_symlink`; `std::os::wasi::fs::symlink_path` is still unstable.
#[cfg(target_os = "wasi")]
#[allow(deprecated)]
pub fn make_link(target: &str, path: &Path) -> io::Result<()> {
    fs::soft_link(target, path)
}

#[cfg(not(windows))]
pub use make_link as make_file_link;

#[cfg(windows)]
pub use std::os::windows::fs::symlink_file as make_file_link;

/// Removes the link at `path`, when there is one, never what it points at.
pub fn remove_link(path: &Path) -> io::Result<()> {
    #[cfg(not(windows))]
    let removed = fs::remove_file(path);
    // A directory link on Windows goes as a folder does.
    #[cfg(windows)]
    let removed = fs::remove_dir(path);
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Fills `root`, the empty partial folder [`whole_folder`] gives, with a file at each path under
/// it, made by `make`: the folders above each are made first, and once every file is made each
/// of those folders is flushed, so it records the files made in it. `whole_folder` flushes
/// `root` itself.
pub fn fill<'a, T>(
    root: &Path,
    files: impl IntoIterator<Item = (&'a str, T)>,
    mut make: impl FnMut(&Path, T) -> io::Result<()>,
) -> Result<(), FillError> {
    let at = |path: &Path| {
        let path = path.to_path_buf();
        move |source| FillError { path, source }
    };
    let mut folders = BTreeSet::new();
    for (inside, file) in files {
        let path = root.join(inside);
        if let Some(parent) = path
            .parent()
            .filter(|parent| *parent != root && !folders.contains(*parent))
        {
            fs::create_dir_all(parent).map_err(at(parent))?;
            folders.extend(
                parent
                    .ancestors()
                    .take_while(|folder| *folder != root)
                    .map(Path::to_path_buf),
            );
        }
        make(&path, file).map_err(at(&path))?;
    }
    for folder in &folders {
        flush_folder(folder).map_err(at(folder))?;
    }
    Ok(())
}

/// Writes a new file read-only, so an editor doesn't save over it by accident, and flushes it.
pub fn create_read_only(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let file = create_new(path, bytes)?;
    #[cfg(not(target_os = "wasi"))]
    {
        let mut permissions = file.metadata()?.permissions();
        permissions.set_readonly(true);
        file.set_permissions(permissions)?;
    }
    // Flushed after the mode changes, so a power cut can't leave a writable file behind.
    file.sync_all()?;
    #[cfg(target_os = "wasi")]
    {
        drop(file);
        if let Some(path) = path.to_str() {
            // A host that can't mark the file read-only can still leave it installed.
            let _ = pak_remote::host::call("read-only", path.as_bytes());
        }
    }
    Ok(())
}

/// Moves the old `folder`, when there is one, to `aside`, then `partial` into its place; if
/// that fails, the old folder goes back.
fn swap(folder: &Path, partial: &Path, aside: &Path) -> io::Result<()> {
    match fs::rename(folder, aside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::rename(partial, folder).inspect_err(|_| {
        // If the old folder can't go back either, the next save puts it back.
        let _ = fs::rename(aside, folder);
    })
}

/// Creates `folder` and each missing folder above it, flushing the folder each is made in.
fn create_folders(folder: &Path) -> io::Result<()> {
    let mut missing = Vec::new();
    for above in folder
        .ancestors()
        .filter(|above| !above.as_os_str().is_empty())
    {
        if exists(above)? {
            break;
        }
        missing.push(above);
    }
    fs::create_dir_all(folder)?;
    missing
        .iter()
        .rev()
        .try_for_each(|created| sync_folder(created))
}

/// Whether anything, a link included, is at `path`.
fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Removes `folder` and all it holds, when there is one, read-only files included: on Unix a
/// file goes from a writable folder whatever its own mode, and on Windows Rust's
/// `remove_dir_all` retries a refused delete with
/// `FILE_DISPOSITION_FLAG_IGNORE_READONLY_ATTRIBUTE`. Its docs: "This function does not follow
/// symbolic links and it will simply remove the symbolic link itself."
pub fn remove_folder(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What a save means for the command: a failed one stops it, an unflushed one only warns.
/// `shown` names the file as the person knows it.
pub fn reported(shown: &str, saved: Result<(), SaveError>) -> Result<(), Failure> {
    match saved {
        Ok(()) => Ok(()),
        Err(SaveError::Unflushed(error)) => {
            output::warning(
                &Message::new(Id::Unflushed)
                    .with("file", shown)
                    .with("reason", io_reason(error.kind())),
            );
            Ok(())
        }
        Err(SaveError::Failed(error)) => Err(Failure::new(
            Message::new(Id::CantSave)
                .with("file", shown)
                .with("reason", io_reason(error.kind())),
        )),
    }
}

/// The partial file beside `path`, with nothing at its name.
fn fresh_partial(path: &Path) -> Result<PathBuf, SaveError> {
    let name = path.file_name().ok_or_else(|| {
        SaveError::Failed(io::Error::new(io::ErrorKind::InvalidInput, "no file name"))
    })?;
    let partial = path.with_file_name(partial_name(&name.to_string_lossy()));
    // What a killed run left there, or a link someone planted, is removed, never written through.
    match fs::remove_file(&partial) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(SaveError::Failed(error)),
        _ => Ok(partial),
    }
}

/// Writes a file that must not exist yet, flushed to disk.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // `sync_all` uses F_FULLFSYNC on Apple systems, so the bytes are on the disk itself.
    create_new(path, bytes)?.sync_all()
}

/// A new file at `path` holding `bytes`, not yet flushed. Anything already at `path` fails it, so
/// a link there is never followed.
pub fn create_new(path: &Path, bytes: &[u8]) -> io::Result<File> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    Ok(file)
}

/// Flushes the rename, so the folder itself records the new file.
fn sync_folder(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => flush_folder(folder),
        _ => flush_folder(Path::new(".")),
    }
}

/// Flushes `folder` itself, so it records the files made or renamed in it.
#[cfg(not(windows))]
pub fn flush_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

/// Windows can't open a folder with `File::open`, so the folder is left to the file system.
#[cfg(windows)]
pub fn flush_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}

/// This run's process id, which names its temporary folders apart from another run's.
#[cfg(not(target_os = "wasi"))]
fn process_id() -> u32 {
    std::process::id()
}

/// A browser has no process ids; a name another run took is skipped as for any taken name.
#[cfg(target_os = "wasi")]
fn process_id() -> u32 {
    0
}

#[cfg(all(test, target_os = "wasi"))]
mod tests {
    use super::{Path, create_read_only, fs};

    #[test]
    fn a_read_only_file_sends_its_opened_path_to_the_host() {
        fs::create_dir_all("/.pak-host").unwrap();
        let path = Path::new("/./café file");
        create_read_only(path, b"contents").unwrap();

        assert_eq!(
            fs::read("/.pak-host/read-only").ok().as_deref(),
            Some(b"/./caf\xc3\xa9 file".as_slice())
        );
    }
}
