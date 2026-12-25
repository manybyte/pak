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

//! pak's words in English: one template per id. `{slot}` fills a slot, `{slot|one|other}` picks a
//! word by the slot's number, `{slot:word}` writes a small number as a word.

use super::Id;

/// The English template of `id`.
#[expect(clippy::too_many_lines, reason = "one table, one line per template")]
pub(super) fn text(id: Id) -> &'static str {
    match id {
        // Command line.
        Id::NoCommand => "pak needs a command",
        Id::UnknownCommand => "pak {command} isn't a command",
        Id::UnknownOption => "pak {command} has no option {option}",
        Id::ProfileOption => "--profile needs a package before it and a profile name after it",
        Id::Commands => {
            "pak init, pak create <source> <path>, pak install, pak remove <pkg>, pak update [pkg], pak outdated, pak list, pak info <pkg>, pak why <pkg>, pak path --kind <kind>, pak verify, pak check or pak it"
        }
        Id::Help => {
            "pak installs and packs packages for retro C and assembly projects.

usage: pak <command> [options]

  pak init [<name>]               write a .pak.json for this folder
  pak create <source> <path>      start a new project from a template
  pak install [<pkg>...]          install what .pak.json lists, or add packages
  pak remove <pkg>                remove a dependency and its folder
  pak update [<pkg>]              move to the newest versions the requirements allow
  pak list                        show the installed dependency tree
  pak outdated                    show newer versions of each dependency
  pak info <pkg>                  show a package's versions, tags, license, profiles and files
  pak why <pkg>                   show what pulled a package in
  pak path [<pkg>] --kind <kind>  print installed locations for the build
  pak verify                      check installed packages against pak.lock
  pak check                       report conflicts in what the build will see
  pak it                          pack this project into <name>.pak

pak help <command> shows what a command takes."
        }
        Id::HelpInit => {
            "usage: pak init [<name>]

Writes a .pak.json that installs as is and adds .paks/ to .gitignore. Asks nothing.
With a name, such as pak init @shawn/libnes, it also writes name and version 0.1.0."
        }
        Id::HelpCreate => {
            "usage: pak create <source> <path>

Creates a new project in <path>, an empty folder, from a template.
<source> is github:<owner>/<repo>[/<folder>][#<rev>] or a folder on this machine."
        }
        Id::HelpInstall => {
            "usage: pak install [<pkg>...] [options]

With no package, installs what .pak.json lists and keeps every version pak.lock pins.
With packages, adds each as a dependency, then installs; if any can't be added, none is.
A package is github:<owner>/<repo>[@<range>][#<rev>], a .pak file or a package folder.

  --locked                  fail if pak.lock is out of date instead of resolving
  --allow-version-conflict  accept a version conflict and record it in allowConflicts
  --allow-fsnames           install names some file systems refuse, with a warning for each
  --profile <profile>       pick the profile of each named package that has profiles"
        }
        Id::HelpRemove => {
            "usage: pak remove <pkg>

Removes a dependency from .pak.json and its folder from .paks/."
        }
        Id::HelpUpdate => {
            "usage: pak update [<pkg>]

Moves every dependency, or the one named, to the newest version its requirement allows,
and rewrites pak.lock."
        }
        Id::HelpList => {
            "usage: pak list

Shows the installed dependency tree."
        }
        Id::HelpOutdated => {
            "usage: pak outdated

Shows each dependency with a newer version, inside and outside its requirement."
        }
        Id::HelpInfo => {
            "usage: pak info <pkg>

Shows a package's versions, tags, license, profiles and files."
        }
        Id::HelpWhy => {
            "usage: pak why <pkg>

Shows the chain of requirements that pulled a package in."
        }
        Id::HelpPath => {
            "usage: pak path [<pkg>] [--kind <kind>]

Prints installed locations for a build, like pkg-config.
With a kind, such as include, lib or cfg, prints those files' folders;
with only a package, prints its folder."
        }
        Id::HelpVerify => {
            "usage: pak verify

Hashes each installed package and names those that no longer match pak.lock."
        }
        Id::HelpCheck => {
            "usage: pak check

Reports version conflicts, more than one version in one link, include path conflicts
and alternatives with no match."
        }
        Id::HelpIt => {
            "usage: pak it [options]

Runs prepack once approved, then builds <name>.pak at the project root.

  --list           print every packed file
  --allow-local    pack a package that depends on a .pak file only this machine has
  --allow-scripts  run prepack without asking
  --allow-fsnames  pack names some file systems refuse, with a warning for each"
        }
        Id::CommandOptions => "pak {command} takes {options}",
        Id::RunCommand => "pak {command}",
        Id::InstallProfile => "pak install {path} --profile {profile}",
        Id::Created => "created {path} from {source}{commit}",
        Id::TemplateCommit => " at {commit}",
        Id::TemplateSource => "{source} isn't a template source",
        Id::TemplateRegistry => "registry templates are not available yet: {source}",
        Id::TemplateBothRefs => "github:{repo} {revision} is ambiguous",
        Id::TemplateOccupied => "{path} isn't an empty folder",
        Id::TemplateManifest => "{source} has no .pak.json",
        Id::TemplateEntry => "{source} has a template entry pak can't copy: {path}",
        Id::CreateProject => "pak create {source} {path}",

        // Done lines.
        Id::Wrote => "wrote {file}",
        Id::AddedLine => "added {line} to {file}",
        Id::Verified => "verified {package} {version}",
        Id::Outdated => {
            "outdated {package}{alias}: current {current}, wanted {wanted}, latest {latest}{changed}"
        }
        Id::SourceChanged => " ({source} changed)",
        Id::Listed => "{indent}listed {key}{package} {version} ({source}){profile}",
        Id::AlreadyListed => "already listed",
        Id::Required => "required this project → {chain}",
        Id::Requirement => "{key} wants {requirement} → {package} {version}{overridden}",
        Id::Overridden => "overridden {package} {version} from {source}",
        Id::OverrideSource => " (overridden from {source})",
        Id::UpToDate => "up to date",
        Id::Inspected => "inspected {package} {version}",
        Id::InfoVersions => "versions: {versions}",
        Id::InfoTags => "tags: {tags}",
        Id::InfoLicense => "license: {license}",
        Id::InfoProfiles => "profiles: {profiles}",
        Id::InfoFiles => "files: {files}",
        Id::InfoProfileFiles => "files (profile {profile}): {files}",
        Id::InfoNone => "none",
        Id::NotSpecified => "not specified",
        Id::InspectPackage => "pak info {package}",
        Id::Installed => "installed {package} {version}{profile}{was}{alias}",
        Id::Switched => "switched to {package} {version}{alias}",
        Id::AsKey => " (as {key})",
        Id::Updated => "updated {package} {version}: {source} changed",
        Id::Removed => "removed {key} ({package} {version})",
        // `key` is the AddedKey piece, left out when the key is the package name.
        Id::Added => "added {key}{package} {version}{profile} ({source})",
        Id::Packed => {
            "packed {file}: {package} {version}, {count} {count|file|files}, {size} bytes"
        }
        Id::Unflushed => "{file} is saved, but the disk hasn't confirmed it yet: {reason}",
        Id::AddedKey => "{key}: ",
        Id::WithProfile => ", profile {profile}",
        Id::Was => " (was {was})",
        Id::VersionChange => "{was} → {version}",

        // Files and folders.
        Id::NotFound => "there's no {path}",
        Id::CantRead => "couldn't read {file}: {reason}",
        Id::CantSave => "couldn't save {file}: {reason}",
        Id::CantRemove => "couldn't remove {file}: {reason}",
        Id::AlreadyExists => "{file} already exists",
        Id::Damaged => "{file} is damaged",
        Id::NeedsNewerPak => "{file} needs a newer pak",
        Id::InFile => "{file}: {problem}",
        Id::NoPermission => "you don't have permission",
        Id::DiskFull => "the disk is full",
        Id::DiskError => "the disk reported an error",
        Id::CantBuild => "pak couldn't build it",
        Id::ThisFolder => "this folder",
        Id::Init => "pak init",
        Id::PointAtPackage => "point at the folder that holds the package's .pak.json",
        Id::InstallAndCommit => "pak install, then commit pak.lock",
        Id::DeleteAndInstall => "delete {file} and run pak install",
        Id::UpdatePak => "update pak",

        // Package names.
        Id::NameShape => "{name} isn't a package name; it should look like {example}",
        Id::NameTooLong => {
            "{name} is too long for a package name; each side of the / is at most {count} characters"
        }
        Id::NameDevice => "{name} can't be a package name: Windows keeps {part} for a device",

        // .pak.json fields.
        Id::FieldText => "{field} should be text in quotes",
        Id::FieldNumber => "{field} should be a whole number",
        Id::FieldList => "{field} should be a list, in [ ]",
        Id::FieldObject => "{field} should be an object, in { }",
        Id::FieldEmpty => "{field} can't be empty",
        Id::FieldLike => "{field} should look like {example}",
        Id::FieldOneLine => "{field} should be one line of at most {count} characters",
        Id::FieldNeeds => "{field} needs {other}",
        Id::FieldNotBoth => "{field} can have {first} or {second}, not both",
        Id::FieldTwice => "{value} is under both {first} and {second}",
        Id::FieldNotDependency => "{field} isn't one of the dependencies",
        Id::FieldUnknown => "pak doesn't know {field}; check its spelling",
        Id::JsonLine => "line {line} isn't valid JSON",
        Id::JsonTwice => "line {line} gives {key} twice",
        Id::BadPath => "{path} isn't a path pak can use: {rule}",
        Id::PlaceKey => "\"{key}\"",
        Id::PlaceIn => "{inner} in {outer}",
        Id::PlaceItem => "item {number} of {outer}",
        Id::PlaceDependency => "dependency \"{key}\"",
        Id::PlaceProfile => "profile \"{key}\"",
        Id::WholeFile => "the file",
        Id::RuleBackslash => "write / in place of \\",
        Id::RuleAbsolute => "start it from the project's folder",
        Id::RuleParent => "keep it inside the project's folder",
        Id::RuleControl => "take out the control character",
        Id::RuleUntidy => "take out the ./ or // in it",

        // pak install --locked.
        Id::LockedMissing => "pak.lock is out of date: it has no {key}",
        Id::LockedProfile => "pak.lock is out of date: {key} now uses another profile",
        Id::LockedUnused => {
            "pak.lock is out of date: it still has {package} {version}, which nothing uses now"
        }
        Id::LockedChanged => "{file} changed since pak.lock was written",
        Id::RunInstall => "pak install",

        // .pak files.
        Id::TooBig => "{file} is too big for pak to install",
        Id::DamagedOrUnsafe => "{file} is damaged or unsafe",
        Id::FreshCopy => "get a fresh copy of {file}",
        Id::Fsnames => "{file} has names some file systems refuse",
        Id::InstallAllowNames => "pak install {file} --allow-fsnames",

        // Packing and folders.
        Id::NeedsNameVersion => "{file} needs \"name\" and \"version\"",
        Id::FilesMissing => "{count} listed {count|file is|files are} missing:",
        Id::SamePlace => "{count} files would land on {path}:",
        Id::OneFile => "{paths} would be one file on macOS or Windows",
        Id::DeviceName => "{path} uses a name Windows keeps for a device",
        Id::FileAndFolder => "{path} is both a file and a folder",
        Id::BadName => "{path} has a name pak can't use",
        Id::BadPattern => "{pattern} in \"exclude\" isn't a pattern pak can read",
        Id::LocalFile => "{package} depends on {file}, a file only this machine has",
        Id::MissingFile => "{path} ({listed})",
        Id::Placed => "{path}",
        Id::PlacedMoved => "{path} (to {target})",
        Id::ListedInFiles => "in \"files\"",
        Id::ListedInProfile => "in profile {profile}",
        Id::AddNameVersion => "add \"name\": \"{name}\", \"version\": \"0.1.0\" to {file}",
        Id::BuildOrPrepack => "build them first, or add a \"prepack\" script that does",
        Id::BuildIn => "build them in {folder} first",
        Id::FixIn => "fix them in {folder}",
        Id::RenameOrAllow => {
            "rename each, or run pak it --allow-fsnames to keep them for systems where they work"
        }
        Id::RenameIt => "rename it",
        Id::DependOnRelease => "depend on {release} instead",
        Id::ReleaseOrAllowLocal => {
            "depend on a release instead, or run pak it --allow-local if everyone installing it has the file"
        }

        // Scripts.
        Id::ScriptAsk => "{script} wants to run in {folder}:\n  {command}\nrun it?",
        Id::ScriptDeclined => "{script} didn't run, since you said no",
        Id::ScriptNeedsApproval => "{script} needs your approval to run: {command}",
        Id::ScriptCantApprove => {
            "--allow-scripts came from {parent}, a script pak ran; only you can approve a script"
        }
        Id::ScriptFailed => "{script} failed{exit}: {command}",
        Id::NoAnswer => "pak couldn't read your answer",
        Id::ExitCode => " (exit {code})",
        Id::ApproveScript => "run pak it in a terminal to be asked, or pak it --allow-scripts",
        Id::PackYourself => "pack {folder} yourself first, or run the outer pak it in a terminal",

        // pak install.
        Id::NotDependency => "{package} is not a dependency of this project",
        Id::AmbiguousDependency => "{package} names more than one dependency: {keys}",
        Id::PickDependency => "pak {command} <dependency key>",
        Id::TwoSources => "two sources hold {package} {version}:",
        Id::SourceLine => "{key}  {source}",
        Id::RenameFork => {
            "the fork needs its own name in its .pak.json, such as @shawn/{name}; or keep only one of them"
        }
        Id::LocalOnly => {
            "pak installs only .pak files and package folders on this machine so far, not {source}"
        }
        Id::NotInstalled => "{package} isn't installed",
        Id::MissingPeer => "{package} needs {peer}, but this project does not depend on it",
        Id::HoldsOther => "{path} holds {found}, not {wanted}",
        Id::NeedsProfile => "{package} needs a profile: {profiles}",
        Id::WhichProfile => "{package} needs a profile: {profiles}. Which one?",
        Id::NoProfile => "{package} has no profile {profile}; its profiles are {profiles}",
        Id::NoProfiles => "{package} has no profiles, so it can't use profile {profile}",
        Id::SamePackage => "{pairs}, and a build can use only one {name}",
        // `others` counts the keys past the first: 1 for two keys ("both"), more for "all".
        Id::SamePackageKeys => {
            "{keys} are {others|both|all} {package}, and a build can use only one {name}"
        }
        Id::InTwoPackages => "{count:word} packages have {path}: {advice}",
        Id::TwoFiles => "{count:word} files have {path}: {advice}",
        Id::IncludeInstead => "include {choices} instead",
        Id::ReplaceInclude => "replace your include with {choices}",
        Id::AlsoFolder => "{path} is also a folder: write {choices}",
        Id::FolderElsewhere => "{path} is a folder in another package: write {choices}",
        Id::Cycle => "{packages} depend on each other in a circle, so pak can't put them in order",
        Id::LinkedTwice => "{package} linked twice",
        Id::LinkedFolder => "  {folder}  ({key})",
        Id::NoAlternative => {
            "{package}: no alternative in {place} matches this project's compatibility"
        }
        Id::KeyIsPackage => "{key} is {package}",
        Id::GivePath => "give its path, starting with ./ or ../",
        Id::InstallPackage => "pak install {package}",
        Id::NameDependency => "name the dependency \"{package}\" in .pak.json",
        Id::AddProfile => "add \"profile\" to {key} in .pak.json",
        Id::AddTemplateProfile => "add \"profile\" to {key} in the template's .pak.json",
        Id::ListOneInUse => "list one of them in \"use\"",
        Id::RemoveOne => "remove one of them from .pak.json",

        Id::GithubCheckUser => "check the name and that the GitHub user {user} can read the repo",
        Id::GithubPasswordRefused => "GitHub refused the password for {user}",
        Id::GithubEnterToken => {
            "GitHub takes a personal access token as the password; run the command again and enter one"
        }
        Id::GithubConnection => "can't reach github.com",
        Id::CheckConnection => "check the internet connection, then run the command again",
        Id::GithubCheckName => {
            "check the name; if the repo is private, run the command in a terminal to sign in to GitHub, or set GITHUB_TOKEN"
        }
        Id::GithubCheckNameSignIn => "check the name; if the repo is private, {sign_in}",
        Id::GithubCheckToken => "check the name and that the token in {token} can read the repo",
        Id::GithubUnauthorized => "GitHub refused the token in {token}",
        Id::GithubReplaceToken => "replace {token} with a working token",
        Id::GithubRateLimited => "GitHub is limiting requests from this machine",
        Id::GithubSetToken => "set GITHUB_TOKEN to a GitHub token, then run the command again",
        Id::GithubLimitSignIn => "{sign_in}, then run the command again",
        Id::GithubWait => "wait a few minutes, then run the command again",
        Id::GithubNoAccess => "the GitHub login has no access to github:{repo}",
        Id::GithubNoAccessSignIn => {
            "sign in with a GitHub login that can read the repo, or set GITHUB_TOKEN"
        }
        Id::GithubNoAccessToken => "set {token} to a token that can read the repo",
        Id::GithubStatus => "github.com answered {status} for github:{repo}",
        Id::GithubTryLater => "run the command again later",
        Id::GithubNotFound => "github:{repo} not found",
        Id::GithubInvalidRefs => "github:{repo} has unreadable repository refs",
        Id::GithubMissingFile => "github:{repo} has no {file} at {reference}",
        Id::GithubPack => "its author builds {file} with pak it and commits it at the repo root",
        Id::TagMustMatch => "the repo's tag and its .pak.json version must match; tell its author",
        Id::GithubOwner => "github:{repo} calls itself {package}, but the repo belongs to {owner}",
        Id::GithubAddedBranch => {
            "added {key}{package} {version}{profile} from {branch} at {commit} (the repo has no version tags)"
        }
        Id::GithubUpdated => "updated {package} {version}{reference}",
        Id::GithubBranch => " ({branch})",
        Id::GithubLocked => "pak.lock is out of date: {key} wants {source}, pak.lock has {version}",
        Id::GithubChanged => "github:{repo} at {commit} no longer matches the checksum in pak.lock",
        Id::GithubArchiveMismatch => {
            "{file} does not hold the name and version in the repo's .pak.json"
        }

        // Versions.
        Id::NoVersion => "{package} has no version {version}",
        Id::TestVersionOnly => "{package} {version} is only out as a test version, {test}",
        Id::NoVersions => "{package} has no versions yet",
        Id::NeedsMissingVersion => {
            "{parent} needs {package} {version}, but {package} has no version {version} yet"
        }
        Id::WantDifferent => "{wanters} want different {package}",
        Id::WantSources => "{wanters} want {package} from different sources",
        Id::GaveUp => {
            "pak couldn't find versions that all fit together; it stopped after {count} tries, at {package}"
        }
        Id::NoRevision => "{repo} has no {revision}",
        Id::RevisionAmbiguous => {
            "{repo} has more than one commit starting {revision}; give more of it"
        }
        Id::TagHolds => "{package} tag {tag} holds version {version}",
        Id::UsingOlder => "using {package} {version}, not {newest}{because}",
        Id::BuiltFor => "{package} was built for {name} {requirement}, using {version}",
        Id::InBuild => "in the build with {key}: {warning}",
        Id::HasVersions => "It has {versions}.",
        Id::HasManyVersions => "It has {count} versions, the newest {versions}.",
        Id::Chain => "{chain} → {package} {version}",
        Id::Because => {
            " ({newest} needs {needs} {requirement}{through}; {other} needs {other_requirement})"
        }
        Id::Through => " through {through}",
        Id::OlderOrAsk => {
            "use an older {parent} that works with {package} {version}, or ask {parent}'s author"
        }
        Id::AskAuthor => "ask {parent}'s author",
        Id::UnusedOverride => "nothing depends on {package}",
        Id::RemoveOverride => "remove \"{package}\" from \"overrides\" in .pak.json",
        Id::PointOverride => "point \"{package}\" in \"overrides\" at a copy of {package}",
        Id::IgnoredOverrides => "ignored overrides in {package}: only the project's own apply",
        Id::OverrideProfile => "{field} is only allowed in dependencies or peerDependencies",
        Id::OverrideName => "{field} must name {package}",
        Id::AllowConflict => {
            "one build links one {package}; if one version works for both, install again with --allow-version-conflict"
        }
    }
}
