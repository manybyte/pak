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

//! An installed package's folder, `.paks/@<owner>/<name>@<version>/`: writing a package into it
//! read-only, and reading back what it holds and its checksum. The disk side of what
//! `pak_core::install` unpacks, which does no I/O.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pak_core::init::INSTALL_FOLDER;
use pak_core::install::{self, Package, Unpacked};
use pak_core::lock::{Lock, Locked, NonEmpty, PackageVersion};
use pak_core::manifest::{self, Dependency, Manifest, PackageName, Source};
use pak_core::message::{Id, Message, ToMessage, io_reason};
use pak_core::pack::{self, ArchivePath, Build, Cksum};
use pak_core::paks::{self, Present, Used};

use crate::output::{self, Failure};
use crate::save::{self, FillError, FolderError, SaveError};

/// Why an install folder could not be written or read.
#[derive(Debug)]
pub enum Error {
    /// The system refused to write at `path`; an older install, if any, is still in place.
    Io { path: PathBuf, source: io::Error },
    /// The system refused to read `path`.
    Read { path: PathBuf, source: io::Error },
    /// What was written is in place at `path`, but its folder wasn't flushed, so a power cut
    /// could still lose it.
    Unflushed { path: PathBuf, source: io::Error },
    /// The folder holds something pak never installs: a link, a special file, or a name that
    /// isn't a package path.
    NotInstalled { path: PathBuf },
    /// The disk holding `path` has `free` bytes free, fewer than the `needed` the package takes;
    /// nothing was written.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the person reads that the disk is full; tests check sizes"
        )
    )]
    NoRoom {
        path: PathBuf,
        needed: u64,
        free: u64,
    },
}

impl Error {
    /// The failure as the person reads it, each path from `root`, the project's folder.
    pub fn failure(&self, root: &Path) -> Failure {
        let shown = |path: &Path| {
            path.strip_prefix(root)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/")
        };
        match self {
            Self::Io { path, source } => Failure::new(
                Message::new(Id::CantSave)
                    .with("file", shown(path))
                    .with("reason", io_reason(source.kind())),
            ),
            Self::Read { path, source } => Failure::new(
                Message::new(Id::CantRead)
                    .with("file", shown(path))
                    .with("reason", io_reason(source.kind())),
            ),
            Self::Unflushed { path, source } => Failure::new(
                Message::new(Id::Unflushed)
                    .with("file", shown(path))
                    .with("reason", io_reason(source.kind())),
            ),
            Self::NotInstalled { path } => {
                Failure::new(Message::new(Id::Damaged).with("file", shown(path)))
                    .resolve(Message::new(Id::DeleteAndInstall).with("file", shown(path)))
            }
            Self::NoRoom { path, .. } => Failure::new(
                Message::new(Id::CantSave)
                    .with("file", shown(path))
                    .with("reason", Message::new(Id::DiskFull)),
            ),
        }
    }

    /// What a failed [`save::whole_folder`] of `folder` means for the install.
    pub fn saving(folder: &Path, error: FolderError<impl Into<Self>>) -> Self {
        let path = folder.to_path_buf();
        match error {
            FolderError::Filling(error) => error.into(),
            FolderError::Save(SaveError::Failed(source)) => Self::Io { path, source },
            FolderError::Save(SaveError::Unflushed(source)) => Self::Unflushed { path, source },
        }
    }
}

impl From<FillError> for Error {
    fn from(error: FillError) -> Self {
        Self::Io {
            path: error.path,
            source: error.source,
        }
    }
}

/// Puts `files` in `folder`, read-only, in place of whatever the folder held, through
/// [`save::whole_folder`]: a failure leaves the older install as it was. A disk without room for
/// the files fails it before anything is written.
pub fn write(folder: &Path, files: &[Unpacked]) -> Result<(), Error> {
    room_for(folder, files.iter().map(|file| file.bytes.len() as u64))?;
    save::whole_folder(folder, |partial| write_files(partial, files))
        .map_err(|error| Error::saving(folder, error))
}

/// A browser's storage can't say how much room it has, so a full one fails the write itself.
#[cfg(target_os = "wasi")]
#[expect(clippy::unnecessary_wraps, reason = "same signature as the disk check")]
fn room_for(_folder: &Path, _sizes: impl Iterator<Item = u64>) -> Result<(), Error> {
    Ok(())
}

/// Checks that the disk `folder` is on, or will be on once made, has room for files of `sizes`
/// bytes, each rounded up to the disk's block size. The older install stays until the new one is
/// in place, so the room is needed on top of it.
#[cfg(not(target_os = "wasi"))]
fn room_for(folder: &Path, sizes: impl Iterator<Item = u64>) -> Result<(), Error> {
    let disk = folder
        .ancestors()
        .map(|above| {
            if above.as_os_str().is_empty() {
                Path::new(".")
            } else {
                above
            }
        })
        .find(|above| fs::symlink_metadata(above).is_ok())
        .unwrap_or(Path::new("."));
    // A disk that can't say how much room it has fails the save of the package's folder.
    let stats = fs4::statvfs(disk).map_err(|source| Error::Io {
        path: folder.to_path_buf(),
        source,
    })?;
    let block = stats.allocation_granularity().max(1);
    let needed = sizes.fold(0, |total: u64, size| {
        total.saturating_add(size.div_ceil(block).saturating_mul(block))
    });
    let free = stats.available_space();
    if needed > free {
        return Err(Error::NoRoom {
            path: folder.to_path_buf(),
            needed,
            free,
        });
    }
    Ok(())
}

/// Writes each file under `root`, an empty folder, read-only and flushed. Its folders stay
/// writable, so deleting a package's folder works as for any folder.
fn write_files(root: &Path, files: &[Unpacked]) -> Result<(), Error> {
    save::fill(
        root,
        files
            .iter()
            .map(|file| (file.path.as_str(), file.bytes.as_slice())),
        |path, bytes| match save::create_read_only(path, bytes) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let metadata = fs::symlink_metadata(path)?;
                if !metadata.is_file() {
                    return Err(error);
                }
                #[cfg(windows)]
                {
                    let mut permissions = metadata.permissions();
                    permissions.set_readonly(false);
                    fs::set_permissions(path, permissions)?;
                }
                // Only the private partial folder is touched; a failed fill leaves the old install whole.
                fs::remove_file(path)?;
                save::create_read_only(path, bytes)
            }
            result => result,
        },
    )?;
    Ok(())
}

/// The package checksum of what `folder` holds, to compare with `pak.lock`.
#[cfg(test)]
pub fn cksum(folder: &Path) -> Result<pack::Cksum, Error> {
    Ok(pak_core::install::cksum(&read(folder)?))
}

/// Every file `folder` holds, read, at its path in the folder.
pub fn read(folder: &Path) -> Result<Vec<Unpacked>, Error> {
    list(folder)?
        .into_iter()
        .map(|(path, on_disk)| {
            let bytes = fs::read(&on_disk).map_err(at(&on_disk))?;
            Ok(Unpacked { path, bytes })
        })
        .collect()
}

/// Every file `folder` holds: its path in the folder, and where it is on disk. Links, the folder
/// itself included, are reported, never followed.
pub fn list(folder: &Path) -> Result<Vec<(ArchivePath, PathBuf)>, Error> {
    if !fs::symlink_metadata(folder).map_err(at(folder))?.is_dir() {
        return Err(Error::NotInstalled {
            path: folder.to_path_buf(),
        });
    }
    let mut files = Vec::new();
    let mut folders = vec![(folder.to_path_buf(), String::new())];
    while let Some((next, prefix)) = folders.pop() {
        for entry in fs::read_dir(&next).map_err(at(&next))? {
            let entry = entry.map_err(at(&next))?;
            let path = entry.path();
            // `file_type` describes the entry itself, never what a link points at.
            let kind = entry.file_type().map_err(at(&path))?;
            let inside = entry
                .file_name()
                .into_string()
                .map(|name| format!("{prefix}{name}"))
                .map_err(|_| Error::NotInstalled { path: path.clone() })?;
            if kind.is_dir() {
                folders.push((path, format!("{inside}/")));
            } else if kind.is_file() {
                let archived = ArchivePath::parse(&inside)
                    .map_err(|_| Error::NotInstalled { path: path.clone() })?;
                files.push((archived, path));
            } else {
                return Err(Error::NotInstalled { path });
            }
        }
    }
    Ok(files)
}

/// The version-free paths under the install folder, including any that need repair.
pub fn links(root: &Path) -> Result<Vec<(PackageName, PathBuf)>, Failure> {
    let mut links = Vec::new();
    let paks = root.join(INSTALL_FOLDER);
    for owner in entries(&paks).map_err(|error| error.failure(root))? {
        if !owner.file_name().to_string_lossy().starts_with('@') {
            continue;
        }
        for entry in entries(&owner.path()).map_err(|error| error.failure(root))? {
            let path = entry.path();
            let relative = path
                .strip_prefix(&paks)
                .expect("the entry is inside the install folder")
                .to_string_lossy()
                .replace('\\', "/");
            if let Ok(name) = PackageName::parse(&relative) {
                links.push((name, path));
            }
        }
    }
    Ok(links)
}

fn entries(folder: &Path) -> Result<Vec<fs::DirEntry>, Error> {
    match fs::read_dir(folder) {
        Ok(entries) => entries.map(|entry| entry.map_err(at(folder))).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(at(folder)(error)),
    }
}

/// The version reached by a package link, even if the target folder has gone away.
pub fn linked(name: &PackageName, path: &Path) -> Option<PackageVersion> {
    let target = link_target(path)?;
    let folder = target.iter().next()?.to_str()?;
    let id = PackageVersion::parse(&format!("@{}/{folder}", name.owner())).ok()?;
    (id.name == *name).then_some(id)
}

/// The link's target relative to the owner's folder. Junctions store absolute paths.
pub fn link_target(path: &Path) -> Option<PathBuf> {
    let target = fs::read_link(path).ok()?;
    if target.is_relative() {
        return Some(target);
    }
    let parent = path.parent()?;
    let absolute = std::path::absolute(parent).ok()?;
    if let Ok(relative) = target.strip_prefix(absolute) {
        return Some(relative.to_path_buf());
    }
    let canonical = fs::canonicalize(parent).ok()?;
    target.strip_prefix(canonical).ok().map(Path::to_path_buf)
}

/// The locked packages selected by the manifest. Links settle ties when a lock contains
/// multiple versions and has no explicit or primary selection for the package.
pub fn selected(
    root: &Path,
    project: &Manifest,
    lock: Option<&Lock>,
) -> Result<Vec<Used>, Failure> {
    let Some(lock) = lock else {
        return Ok(Vec::new());
    };
    let overridden = |id: &PackageVersion| {
        project
            .overrides
            .iter()
            .any(|entry| entry.key == id.name.to_string())
    };
    let mut direct = BTreeMap::new();
    for dependency in &project.dependencies {
        let id = locked_dependency(lock, dependency)
            .or_else(|| lock.dependency(&dependency.key).filter(|id| overridden(id)));
        let Some(id) = id else { continue };
        let used = project.uses.contains(&dependency.key);
        let (selected, any_used) = direct.entry(id).or_insert((dependency, false));
        let rank = |dep: &Dependency| (dep.profile.is_some(), project.uses.contains(&dep.key));
        if !overridden(id) || rank(dependency) > rank(selected) {
            *selected = dependency;
        }
        if overridden(id) {
            *any_used |= used;
        } else {
            *any_used = used;
        }
    }
    let mut by_name = BTreeMap::new();
    let mut linked = None;
    for id in lock.packages().keys() {
        let dependency = direct.get(id);
        let priority = if dependency.is_some_and(|(_, used)| *used) {
            3
        } else if dependency.is_some() {
            2
        } else {
            u8::from(!lock.aliases().values().any(|aliased| aliased == id))
        };
        let (chosen, rank) = by_name.entry(id.name.name()).or_insert((id, priority));
        if priority > *rank {
            (*chosen, *rank) = (id, priority);
        } else if priority == *rank && id != *chosen {
            if linked.is_none() {
                linked = Some(
                    links(root)?
                        .into_iter()
                        .filter_map(|(name, path)| self::linked(&name, &path))
                        .collect::<BTreeSet<_>>(),
                );
            }
            if linked.as_ref().is_some_and(|ids| ids.contains(id)) {
                *chosen = id;
            }
        }
    }
    let mut selected: Vec<_> = by_name
        .into_values()
        .map(|(id, _)| Used {
            name: id.name.clone(),
            version: id.version.clone(),
            profile: direct.get(id).and_then(|(dep, _)| dep.profile.clone()),
        })
        .collect();
    selected.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(selected)
}

pub fn locked_dependency<'a>(lock: &'a Lock, dep: &Dependency) -> Option<&'a PackageVersion> {
    if let Some(aliased) = NonEmpty::new(&dep.key).and_then(|key| lock.aliases().get(&key)) {
        return Some(aliased);
    }
    let mut matching = lock.packages().iter().filter_map(|(id, record)| {
        let matches = match (&dep.source, record) {
            (Source::File { path }, Locked::File { path: other, .. })
            | (Source::Path { path, .. }, Locked::Path { path: other, .. }) => path == other,
            (Source::Github { repo, .. }, Locked::Github { repo: other, .. }) => repo == other,
            (Source::Registry { name, .. }, Locked::Registry { .. }) => *name == id.name,
            _ => false,
        };
        matches.then_some(id)
    });
    let first = matching.next()?;
    let second = matching.next();
    if second.is_none() {
        return Some(first);
    }
    std::iter::once(first)
        .chain(second)
        .chain(matching)
        .find(|id| {
            id.name.to_string() == dep.key && !lock.aliases().values().any(|aliased| aliased == *id)
        })
}

/// Reads the versioned folder even when the lock already records the wanted package.
pub fn present(
    root: &Path,
    package: &Package,
    build: &Build,
    project: &Manifest,
    installed: Option<&Cksum>,
    allow_fsnames: bool,
) -> Result<Option<Present>, Failure> {
    let folder = root
        .join(INSTALL_FOLDER)
        .join(paks::folder(&package.name, &package.version).as_str());
    let files = match read(&folder) {
        Ok(files) => files,
        Err(Error::Read { path, source })
            if path == folder && source.kind() == io::ErrorKind::NotFound =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error.failure(root)),
    };
    let actual = install::cksum(&files);
    let expected = installed.unwrap_or(&package.cksum);
    if &actual == expected || (allow_fsnames && matches_on_disk(&folder, package, build, &files)) {
        return Ok(Some(Present {
            cksum: expected.clone(),
            profile: None,
        }));
    }
    let paths: Vec<_> = files.iter().map(|file| &file.path).collect();
    Ok(Some(Present {
        cksum: actual,
        profile: paks::installed_profile(&package.manifest, project, &paths),
    }))
}

/// When permitted names alias on this filesystem, the last file written to a path wins.
fn matches_on_disk(folder: &Path, package: &Package, build: &Build, files: &[Unpacked]) -> bool {
    let mut wanted = BTreeMap::new();
    for file in &package.files {
        if build.files.contains(&file.path) {
            let Ok(path) = fs::canonicalize(folder.join(file.path.as_str())) else {
                return false;
            };
            wanted.insert(path, &file.bytes);
        }
    }
    wanted.len() == files.len()
        && files.iter().all(|file| {
            fs::canonicalize(folder.join(file.path.as_str()))
                .ok()
                .and_then(|path| wanted.get(&path))
                == Some(&&file.bytes)
        })
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |source| Error::Read {
        path: path.to_path_buf(),
        source,
    }
}

/// The package folder's damage message, with the command that restores it.
pub fn damaged(used: &Used) -> Failure {
    let shown = format!(
        "{INSTALL_FOLDER}/{}",
        paks::folder(&used.name, &used.version)
    );
    Failure::new(Message::new(Id::Damaged).with("file", shown.as_str()))
        .resolve(Message::new(Id::DeleteAndInstall).with("file", shown))
}

/// An installed package's listing, reporting a missing package or a damaged folder.
pub fn files(root: &Path, used: &Used) -> Result<Vec<(ArchivePath, PathBuf)>, Failure> {
    let on_disk = root
        .join(INSTALL_FOLDER)
        .join(paks::folder(&used.name, &used.version).as_str());
    list(&on_disk).map_err(|error| match error {
        Error::Read { path, source }
            if path == on_disk && source.kind() == io::ErrorKind::NotFound =>
        {
            Failure::new(Message::new(Id::NotInstalled).with("package", used.name.to_string()))
                .resolve(Message::new(Id::RunInstall))
        }
        Error::NotInstalled { .. } => damaged(used),
        other => other.failure(root),
    })
}

/// Reads an installed manifest, reporting damage and unknown fields without choosing a build.
pub fn manifest(root: &Path, used: &Used) -> Result<Manifest, Failure> {
    let folder = root
        .join(INSTALL_FOLDER)
        .join(paks::folder(&used.name, &used.version).as_str());
    let metadata = fs::symlink_metadata(&folder).map_err(|source| {
        if source.kind() == io::ErrorKind::NotFound {
            Failure::new(
                Message::new(Id::NotInstalled)
                    .with("package", format!("{} {}", used.name, used.version)),
            )
            .resolve(Message::new(Id::RunInstall))
        } else {
            Error::Read {
                path: folder.clone(),
                source,
            }
            .failure(root)
        }
    })?;
    if !metadata.is_dir() {
        return Err(damaged(used));
    }
    let path = folder.join(manifest::FILE_NAME);
    let text = fs::read_to_string(&path).map_err(|source| {
        if matches!(
            source.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::InvalidData
        ) {
            damaged(used)
        } else {
            Error::Read {
                path: path.clone(),
                source,
            }
            .failure(root)
        }
    })?;
    let parsed = manifest::parse(&text).map_err(|_| damaged(used))?;
    if parsed.manifest.name.as_ref() != Some(&used.name)
        || used
            .version
            .release()
            .is_some_and(|version| parsed.manifest.version.as_ref() != Some(version))
    {
        return Err(damaged(used));
    }
    for warning in &parsed.warnings {
        output::warning(
            &Message::new(Id::InFile)
                .with("file", format!("{} {}", used.name, used.version))
                .with("problem", warning.to_message()),
        );
    }
    Ok(parsed.manifest)
}

/// The installed manifest and selected build, without reopening the package's source archive.
pub fn build(root: &Path, used: &Used, project: &Manifest) -> Result<(Manifest, Build), Failure> {
    let files = files(root, used)?;
    let manifest = manifest(root, used)?;
    let archive: Vec<_> = files.iter().map(|(path, _)| path).collect();
    let inferred = used
        .profile
        .is_none()
        .then(|| paks::installed_profile(&manifest, project, &archive))
        .flatten();
    let profile = used.profile.as_deref().or(inferred.as_deref());
    let build = pack::build(&manifest, profile, project, &archive)
        .map_err(|error| Failure::new(error.to_message()).resolve(Message::new(Id::RunInstall)))?;
    Ok((manifest, build))
}
