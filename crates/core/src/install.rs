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

//! Installing a package: unpacking its `.pak` only once every entry is known to be safe.

mod add;
mod directory;
mod error;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use zip::read::ZipFile;
use zip::result::ZipError;
use zip::{CompressionMethod, ZipArchive};

use crate::fsname::{has_git_name, has_windows_device};
use crate::lock::PackageVersion;
use crate::manifest::{self, Dependency, GitPin, Manifest, PackageName, PathError, Source};
use crate::message::{Message, ToMessage};
use crate::pack::{self, ArchivePath, Build, Cksum, Layout};
use crate::paks;
use crate::problems::Problems;

pub use add::{
    Added, add, added, cant_install, folder_files, folder_manifest, folder_package, local_path,
    not_found, read_archive,
};
pub use error::{Error, PeerError, PeerProblem, Problem, ReadError};

/// How large a `.pak` may be, spec → Install limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The archive itself, in bytes.
    pub package: u64,
    /// Each file, unpacked, in bytes.
    pub file: u64,
    /// All files, unpacked, in bytes.
    pub total: u64,
    /// Entries in the archive, folders included.
    pub entries: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            package: 64 * 1024 * 1024,
            file: 64 * 1024 * 1024,
            total: 256 * 1024 * 1024,
            entries: 10_000,
        }
    }
}

/// A file unpacked from a `.pak`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// Where it goes in the package's install folder.
    pub path: ArchivePath,
    /// What it holds.
    pub bytes: Vec<u8>,
}

/// A `.pak` or a package's project folder read for installing: the package its `.pak.json`
/// names, and the files it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: PackageName,
    pub version: crate::lock::Version,
    pub manifest: Manifest,
    /// Accepted manifest fields the host should warn about when it reads the package.
    pub manifest_warnings: Vec<manifest::Warning>,
    /// Every file, sorted by path; from a folder, only those it copies ([`Package::copied`]).
    pub files: Vec<Unpacked>,
    /// The checksum of `files`, the one `pak it` printed for a `.pak` and `pak.lock` records.
    pub cksum: Cksum,
}

impl Package {
    /// Unpacks `pak` as [`unpack`] does, then reads its `.pak.json`.
    ///
    /// # Errors
    ///
    /// Returns why the archive is unsafe, or why its `.pak.json` doesn't name a package.
    pub fn read(pak: &[u8], limits: &Limits) -> Result<Self, ReadError> {
        Self::from_files(unpack(pak, limits).map_err(ReadError::Unsafe)?)
    }

    /// Reads a package while returning permitted filesystem-name problems as warnings.
    ///
    /// # Errors
    ///
    /// Returns every other reason [`Self::read`] refuses the package.
    pub fn read_allowing_names(
        pak: &[u8],
        limits: &Limits,
    ) -> Result<(Self, Vec<Problem>), ReadError> {
        let (files, names) = unpack_allowing_names(pak, limits).map_err(ReadError::Unsafe)?;
        Ok((Self::from_files(files)?, names))
    }

    /// Reads the package `files` hold, as `pak it` would pack them from a project folder: sorted
    /// by path.
    ///
    /// # Errors
    ///
    /// Returns why the files don't make a package.
    pub fn from_files(mut files: Vec<Unpacked>) -> Result<Self, ReadError> {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let text = files
            .iter()
            .find(|file| file.path.as_str() == manifest::FILE_NAME)
            .map(|file| String::from_utf8_lossy(&file.bytes))
            .ok_or(ReadError::NoManifest)?;
        let parsed = manifest::parse(&text).map_err(ReadError::Manifest)?;
        let manifest = parsed.manifest;
        let (Some(name), Some(version)) = (manifest.name.clone(), manifest.version.clone()) else {
            return Err(ReadError::Unnamed);
        };
        let cksum = cksum(&files);
        Ok(Self {
            name,
            version: version.into(),
            manifest,
            manifest_warnings: parsed.warnings,
            files,
            cksum,
        })
    }

    /// The package as a path dependency copies it: only `build`'s files, with their checksum,
    /// which `pak.lock` records for a folder (spec → Lockfile).
    #[must_use]
    pub fn copied(mut self, build: &Build) -> Self {
        self.files.retain(|file| build.files.contains(&file.path));
        self.cksum = cksum(&self.files);
        self
    }

    /// Its name and version, as `pak.lock` records it.
    #[must_use]
    pub fn id(&self) -> PackageVersion {
        PackageVersion {
            name: self.name.clone(),
            version: self.version.clone(),
        }
    }
}

/// The `.pak.json` text with the dependency `pak install <argument>` adds for `package`, read
/// from `source` with `profile` picked, and its key: a `.pak` file under the package's name, a
/// folder under its full name, and a GitHub repository under its name, with the argument's own
/// pin, else the tag's minor series (its exact version for a library), else the branch.
///
/// # Errors
///
/// Returns every problem with `text`, as [`manifest::parse`] does.
///
/// # Panics
///
/// Never: a version tag installs a release.
pub fn with_dependency(
    text: &str,
    source: &paks::Location,
    package: &Package,
    profile: Option<&str>,
    argument: &str,
    is_library: bool,
) -> Result<(String, String), manifest::Error> {
    Ok(match source {
        paks::Location::File(path) => {
            let key = package.name.name().to_owned();
            (
                manifest::with_file_dependency(text, &key, path, profile)?,
                key,
            )
        }
        paks::Location::Folder(path) => {
            let key = package.name.to_string();
            (
                manifest::with_path_dependency(text, &key, path, profile)?,
                key,
            )
        }
        paks::Location::Github {
            repo,
            reference,
            is_tag,
            ..
        } => {
            let key = package.name.name().to_owned();
            let value = if argument.contains('@') || argument.contains('#') {
                argument.to_owned()
            } else if *is_tag {
                let version = package
                    .version
                    .release()
                    .expect("a version tag installs a release");
                if is_library {
                    format!("github:{repo}@={version}")
                } else {
                    format!("github:{repo}@{}.{}", version.major, version.minor)
                }
            } else {
                format!("github:{repo}#{reference}")
            };
            (
                manifest::with_github_dependency(text, &key, &value, profile)?,
                key,
            )
        }
    })
}

/// Checks that the project's own chosen dependencies supply each installed package's peers.
/// Returns newly accepted conflicts and warnings for every accepted peer mismatch.
///
/// # Errors
///
/// Returns missing peers and version mismatches the project has not accepted.
///
/// # Panics
///
/// Only on a bug in pak: every read package has a manifest version.
pub fn peers(
    project: &Manifest,
    packages: &[(&str, &Package)],
    used: &[paks::Used],
    allow_version_conflict: bool,
) -> Result<(Vec<PackageName>, Vec<Message>), PeerError> {
    let is_used = |package: &Package| {
        used.iter()
            .any(|selected| selected.name == package.name && selected.version == package.version)
    };
    let roots: Vec<_> = project
        .dependencies
        .iter()
        .filter_map(|dependency| {
            let (_, package) = packages
                .iter()
                .find(|(key, package)| *key == dependency.key && is_used(package))?;
            Some((dependency, *package))
        })
        .collect();
    let mut accepted = Vec::new();
    let mut warnings = Vec::new();
    let mut problems = Vec::new();
    for (_, package) in packages {
        for peer in &package.manifest.peer_dependencies {
            let Some((_, chosen)) = roots
                .iter()
                .find(|(dependency, chosen)| peer_matches(peer, dependency, chosen))
            else {
                let peer = match &peer.source {
                    Source::Registry { name, .. } | Source::Path { name, .. } => name.to_string(),
                    Source::Github { repo, .. } => format!("github:{repo}"),
                    Source::File { .. } => peer.key.clone(),
                };
                problems.push(PeerProblem::Missing {
                    package: package.name.clone(),
                    peer,
                });
                continue;
            };
            let requirement = match &peer.source {
                Source::Registry { requirement, .. }
                | Source::Github {
                    pin: Some(GitPin::Requirement(requirement)),
                    ..
                } => Some(requirement),
                Source::Path { version, .. } => version.as_ref(),
                Source::Github { .. } | Source::File { .. } => None,
            };
            let Some(requirement) = requirement else {
                continue;
            };
            let version = chosen
                .manifest
                .version
                .as_ref()
                .expect("a read package has a manifest version");
            if requirement.matches(version) {
                continue;
            }
            if allow_version_conflict || project.allow_conflicts.contains(&chosen.name) {
                if !project.allow_conflicts.contains(&chosen.name)
                    && !accepted.contains(&chosen.name)
                {
                    accepted.push(chosen.name.clone());
                }
                let warning = crate::resolve::Warning::BuiltFor {
                    by: package.name.clone(),
                    name: chosen.name.clone(),
                    requirement: requirement.clone(),
                    version: version.clone(),
                }
                .to_message();
                if !warnings.contains(&warning) {
                    warnings.push(warning);
                }
            } else {
                problems.push(PeerProblem::Conflict(crate::resolve::Problem::Conflict {
                    package: chosen.name.clone(),
                    chains: vec![
                        crate::resolve::Chain {
                            packages: Vec::new(),
                            requirement: semver::VersionReq::parse(&format!("={version}"))
                                .expect("an exact version is a requirement"),
                        },
                        crate::resolve::Chain {
                            packages: vec![package.name.clone()],
                            requirement: requirement.clone(),
                        },
                    ],
                }));
            }
        }
    }
    Problems::unless_empty(problems)?;
    Ok((accepted, warnings))
}

fn peer_matches(peer: &Dependency, root: &Dependency, package: &Package) -> bool {
    match &peer.source {
        Source::Registry { name, .. } | Source::Path { name, .. } => package.name == *name,
        Source::Github { repo, .. } => {
            matches!(&root.source, Source::Github { repo: chosen, .. } if chosen == repo)
        }
        Source::File { .. } => peer.key == package.name.to_string(),
    }
}

/// Unpacks a `.pak`'s files, sorted by path.
///
/// The zip's listing is checked whole before any file is unpacked, and each file is read to at
/// most one byte past the size the listing gave it, so a hostile archive costs no more than the
/// limits allow.
///
/// # Errors
///
/// Returns every reason the archive is unsafe, spec → Install safety and Install limits.
pub fn unpack(pak: &[u8], limits: &Limits) -> Result<Vec<Unpacked>, Error> {
    let (mut zip, listing) = open(pak, limits)?;
    let Listing {
        files,
        mut problems,
        names,
    } = listing;
    problems.extend(names);
    Problems::unless_empty(problems)?;
    read(&mut zip, files)
}

/// Unpacks a `.pak`'s files as [`unpack`] does, but lets through names that clash on macOS or
/// Windows, or that Windows keeps for devices, and returns each such problem as a warning:
/// `pak install --allow-fsnames`. Where the file system reads two files as one, the file
/// written last replaces the other; where it reads a file and a folder as one, writing the
/// second fails.
///
/// # Errors
///
/// Returns every other reason the archive is unsafe.
pub fn unpack_allowing_names(
    pak: &[u8],
    limits: &Limits,
) -> Result<(Vec<Unpacked>, Vec<Problem>), Error> {
    let (mut zip, listing) = open(pak, limits)?;
    Problems::unless_empty(listing.problems)?;
    Ok((read(&mut zip, listing.files)?, listing.names))
}

/// The zip and its listing, once the archive's size, end record and directory pass.
fn open<'a>(pak: &'a [u8], limits: &Limits) -> Result<(Zip<'a>, Listing), Error> {
    let size = u64::try_from(pak.len()).unwrap_or(u64::MAX);
    if size > limits.package {
        return Err(only(Problem::PackageTooLarge {
            size,
            limit: limits.package,
        }));
    }
    directory::check(pak, limits)?;
    let mut zip = ZipArchive::new(Cursor::new(pak)).map_err(|cause| {
        only(Problem::NotZip {
            cause: cause.to_string(),
        })
    })?;
    let listing = list(&mut zip, limits);
    Ok((zip, listing))
}

/// The package checksum of `files`.
#[must_use]
pub fn cksum<'a>(files: impl IntoIterator<Item = &'a Unpacked>) -> Cksum {
    let listed: Vec<(&ArchivePath, &[u8])> = files
        .into_iter()
        .map(|file| (&file.path, file.bytes.as_slice()))
        .collect();
    pack::cksum(&listed)
}

fn only(problem: Problem) -> Error {
    Problems::new(vec![problem])
}

type Zip<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// A file as the listing gives it: where the archive holds it, and its unpacked size.
struct Listed {
    index: usize,
    size: u64,
}

/// What the listing shows: the files it holds, every problem but the names, and the problems
/// with names that clash on macOS or Windows or that Windows keeps for devices.
struct Listing {
    files: BTreeMap<ArchivePath, Listed>,
    problems: Vec<Problem>,
    names: Vec<Problem>,
}

/// What an entry is, by the Unix file type the archive records, or by a name ending in `/`.
enum Kind {
    File,
    Folder,
    Link,
    Special,
}

impl Kind {
    fn of(entry: &ZipFile<'_, Cursor<&[u8]>>) -> Self {
        const FILE_TYPE: u32 = 0o170_000;
        match entry.unix_mode().map(|mode| mode & FILE_TYPE) {
            Some(0o120_000) => Self::Link,
            Some(0o040_000) => Self::Folder,
            _ if entry.is_dir() => Self::Folder,
            None | Some(0 | 0o100_000) => Self::File,
            Some(_) => Self::Special,
        }
    }
}

/// The files the archive lists, by path, and every problem with its entries.
fn list(zip: &mut Zip, limits: &Limits) -> Listing {
    let mut problems = Vec::new();
    let mut names = Vec::new();
    let mut files = BTreeMap::new();
    let mut folders = Vec::new();
    let mut twice = Vec::new();
    let mut total: u64 = 0;
    for index in 0..zip.len() {
        let name = zip.name_for_index(index).unwrap_or_default().to_owned();
        let (kind, size, is_readable) = match zip.by_index_raw(index) {
            Ok(entry) => (Kind::of(&entry), entry.size(), is_readable(&entry)),
            Err(cause) => {
                problems.push(Problem::Damaged {
                    name,
                    cause: cause.to_string(),
                });
                continue;
            }
        };
        let path = match kind {
            Kind::Folder => name.strip_suffix('/').unwrap_or(&name),
            _ => &name,
        };
        let path = match ArchivePath::parse(path) {
            Ok(path) => path,
            Err(PathError::Parent | PathError::Absolute) => {
                problems.push(Problem::Escapes { name });
                continue;
            }
            Err(cause) => {
                problems.push(Problem::BadPath { name, cause });
                continue;
            }
        };
        if has_git_name(path.as_str()) {
            problems.push(Problem::Git { name });
            continue;
        }
        if has_windows_device(path.as_str()) {
            names.push(Problem::Device { name: name.clone() });
        }
        match kind {
            Kind::Link => problems.push(Problem::Link { name }),
            Kind::Special => problems.push(Problem::Special { name }),
            Kind::Folder => folders.push(path),
            Kind::File => {
                if !is_readable {
                    problems.push(Problem::Unsupported { name: name.clone() });
                }
                if size > limits.file {
                    problems.push(Problem::FileTooLarge {
                        path: path.clone(),
                        size,
                        limit: limits.file,
                    });
                }
                total = total.saturating_add(size);
                if files.insert(path.clone(), Listed { index, size }).is_some() {
                    twice.push(Problem::Twice { name });
                }
            }
        }
    }
    if total > limits.total {
        problems.push(Problem::TotalTooLarge {
            size: total,
            limit: limits.total,
        });
    }
    problems.extend(twice);
    let mut layout = Layout::default();
    for path in files.keys() {
        layout.add(path, false);
    }
    for path in &folders {
        layout.add(path, true);
    }
    names.extend(
        layout
            .case_clashes()
            .into_iter()
            .map(|paths| Problem::CaseClash { paths }),
    );
    problems.extend(
        layout
            .files_and_folders()
            .into_iter()
            .map(|path| Problem::FileAndFolder { path }),
    );
    Listing {
        files,
        problems,
        names,
    }
}

/// Whether the reader can unpack an entry: not encrypted, and stored or deflated as `pak it`
/// writes it.
fn is_readable(entry: &ZipFile<'_, Cursor<&[u8]>>) -> bool {
    !entry.encrypted()
        && matches!(
            entry.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        )
}

fn read(zip: &mut Zip, files: BTreeMap<ArchivePath, Listed>) -> Result<Vec<Unpacked>, Error> {
    let mut problems = Vec::new();
    let mut unpacked = Vec::with_capacity(files.len());
    for (path, listed) in files {
        match read_file(zip, &listed) {
            Ok(bytes) if u64::try_from(bytes.len()).ok() != Some(listed.size) => {
                problems.push(Problem::WrongSize { path });
            }
            Ok(bytes) => unpacked.push(Unpacked { path, bytes }),
            Err(cause) => problems.push(Problem::Damaged {
                name: path.to_string(),
                cause: cause.to_string(),
            }),
        }
    }
    Problems::unless_empty(problems)?;
    Ok(unpacked)
}

/// A file's bytes, read to one byte past its listed size: a file that unpacks to more than the
/// listing said stops there, and one that unpacks to its size or less gets its checksum checked.
fn read_file(zip: &mut Zip, listed: &Listed) -> Result<Vec<u8>, ZipError> {
    let entry = zip.by_index(listed.index)?;
    // The listed size is within the limits already checked.
    let mut bytes = Vec::with_capacity(usize::try_from(listed.size).unwrap_or_default());
    entry
        .take(listed.size.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
