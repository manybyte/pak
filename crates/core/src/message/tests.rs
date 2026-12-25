// SPDX-FileCopyrightText: 2026 Shawn Bullock
// SPDX-FileCopyrightText: 2026 Abhishek Mallepalli
// SPDX-License-Identifier: MIT
//
// Origin:         https://github.com/manybyte/pak
//
// Author:         Shawn Bullock (@shawnthehumble),
//                   via https://github.com/manybyte/pak
// Co-author:      Abhishek Mallepalli (@noisethanks),
//                   via https://github.com/manybyte/pak
//
// Copyright (c) 2026 Shawn Bullock
// Copyright (c) 2026 Abhishek Mallepalli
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

use std::io::ErrorKind;

use super::{ENGLISH, Id, Join, Message, Value, io_reason};

fn m(id: Id) -> Message {
    Message::new(id)
}

fn list(items: &[&str], join: Join) -> Value {
    Value::list(items.iter().copied(), join)
}

fn place_key(key: &str) -> Message {
    m(Id::PlaceKey).with("key", key)
}

/// A filled example of `id`, as pak would build it.
#[expect(clippy::too_many_lines, reason = "one example per template")]
fn example(id: Id) -> Message {
    let lib = "@manybyte/libnes";
    match id {
        Id::Created => m(id)
            .with("path", "myproject")
            .with("source", "./template")
            .with("commit", None::<Message>),
        Id::TemplateCommit => m(id).with("commit", "abc1234"),
        Id::TemplateSource | Id::TemplateRegistry | Id::TemplateManifest => {
            m(id).with("source", "github:acme/templates")
        }
        Id::TemplateBothRefs => m(id)
            .with("repo", "acme/templates")
            .with("revision", "main"),
        Id::TemplateOccupied => m(id).with("path", "myproject"),
        Id::TemplateEntry => m(id).with("source", "./template").with("path", "special"),
        Id::CreateProject => m(id).with("source", "<source>").with("path", "myproject"),
        Id::NoCommand
        | Id::AlreadyListed
        | Id::InfoNone
        | Id::NotSpecified
        | Id::ProfileOption
        | Id::Commands
        | Id::Help
        | Id::HelpInit
        | Id::HelpCreate
        | Id::HelpInstall
        | Id::HelpRemove
        | Id::HelpUpdate
        | Id::HelpList
        | Id::HelpOutdated
        | Id::HelpInfo
        | Id::HelpWhy
        | Id::HelpPath
        | Id::HelpVerify
        | Id::HelpCheck
        | Id::HelpIt
        | Id::UpToDate
        | Id::NoPermission
        | Id::DiskFull
        | Id::DiskError
        | Id::CantBuild
        | Id::ThisFolder
        | Id::Init
        | Id::PointAtPackage
        | Id::InstallAndCommit
        | Id::UpdatePak
        | Id::WholeFile
        | Id::RuleBackslash
        | Id::RuleAbsolute
        | Id::RuleParent
        | Id::RuleControl
        | Id::RuleUntidy
        | Id::RunInstall
        | Id::ListedInFiles
        | Id::BuildOrPrepack
        | Id::RenameOrAllow
        | Id::RenameIt
        | Id::ReleaseOrAllowLocal
        | Id::NoAnswer
        | Id::ApproveScript
        | Id::GivePath
        | Id::ListOneInUse
        | Id::RemoveOne
        | Id::GithubConnection
        | Id::CheckConnection
        | Id::GithubCheckName
        | Id::GithubRateLimited
        | Id::GithubSetToken
        | Id::GithubWait
        | Id::GithubNoAccessSignIn
        | Id::GithubTryLater
        | Id::GithubEnterToken
        | Id::TagMustMatch => m(id),
        Id::GithubCheckNameSignIn | Id::GithubLimitSignIn => {
            m(id).with("sign_in", "sign in with the editor's GitHub login")
        }
        Id::GithubCheckUser | Id::GithubPasswordRefused => m(id).with("user", "octocat"),
        Id::GithubCheckToken
        | Id::GithubUnauthorized
        | Id::GithubReplaceToken
        | Id::GithubNoAccessToken => m(id).with("token", "GITHUB_TOKEN"),
        Id::GithubStatus => m(id)
            .with("repo", "manybyte/libnes")
            .with("status", 500_u64),
        Id::GithubNotFound | Id::GithubInvalidRefs | Id::GithubNoAccess => {
            m(id).with("repo", "manybyte/libnes")
        }
        Id::GithubMissingFile => m(id)
            .with("repo", "manybyte/libnes")
            .with("file", "libnes.pak")
            .with("reference", "tag v0.2.1"),
        Id::GithubPack | Id::GithubArchiveMismatch => m(id).with("file", "libnes.pak"),
        Id::GithubOwner => m(id)
            .with("repo", "shawn/libnes-fix")
            .with("package", lib)
            .with("owner", "shawn"),
        Id::GithubAddedBranch => m(id)
            .with("key", example(Id::AddedKey))
            .with("package", lib)
            .with("version", "0.2.1")
            .with("profile", None::<Message>)
            .with("branch", "main")
            .with("commit", "a1b2c3d"),
        Id::GithubUpdated => m(id)
            .with("package", lib)
            .with("version", example(Id::VersionChange))
            .with("reference", example(Id::GithubBranch)),
        Id::GithubBranch => m(id).with("branch", "main"),
        Id::GithubLocked => m(id)
            .with("key", "libnes")
            .with("source", "github:manybyte/libnes@0.1")
            .with("version", "0.2.1"),
        Id::GithubChanged => m(id)
            .with("repo", "manybyte/libnes")
            .with("commit", "a1b2c3d"),
        Id::UnknownCommand => m(id).with("command", "verify"),
        Id::RunCommand => m(id).with("command", "list"),
        Id::UnknownOption => m(id).with("command", "it").with("option", "--force"),
        Id::CommandOptions => m(id)
            .with("command", "it")
            .with("options", list(&["--list", "--allow-scripts"], Join::And)),
        Id::InstallProfile => m(id).with("path", "../libnes").with("profile", "unrom"),
        Id::Wrote | Id::AlreadyExists | Id::NeedsNameVersion => m(id).with("file", ".pak.json"),
        Id::InfoVersions => m(id).with("versions", list(&["0.2.0", "0.2.1"], Join::Comma)),
        Id::InfoTags => m(id).with("tags", list(&["nes", "ca65"], Join::Comma)),
        Id::InfoLicense => m(id).with("license", "MIT"),
        Id::InfoProfiles => m(id).with("profiles", list(&["nrom", "unrom"], Join::Comma)),
        Id::InfoFiles => m(id).with("files", "inc"),
        Id::InfoProfileFiles => m(id)
            .with("profile", "unrom")
            .with("files", "lib/unrom.lib"),
        Id::InspectPackage => m(id).with("package", "github:manybyte/libnes"),
        Id::AddedLine => m(id).with("line", ".paks/").with("file", ".gitignore"),
        Id::Outdated => m(id)
            .with("package", lib)
            .with("alias", None::<Message>)
            .with("current", "0.2.0")
            .with("wanted", "0.2.1")
            .with("latest", "0.3.0")
            .with("changed", None::<Message>),
        Id::SourceChanged => m(id).with("source", "../libnes"),
        Id::Listed => m(id)
            .with("indent", "  ")
            .with("key", example(Id::AddedKey))
            .with("package", lib)
            .with("version", "0.2.1")
            .with("source", "github:manybyte/libnes#3c4d5e6")
            .with("profile", None::<Message>),
        Id::Required => m(id).with("chain", example(Id::Requirement)),
        Id::Requirement => m(id)
            .with("key", "libnes")
            .with("requirement", "github:manybyte/libnes@0.2")
            .with("package", lib)
            .with("version", "0.2.1")
            .with("overridden", None::<Message>),
        Id::Overridden => m(id)
            .with("package", lib)
            .with("version", "0.2.1")
            .with("source", "path:patches/libnes"),
        Id::OverrideSource => m(id).with("source", "path:patches/libnes"),
        Id::Inspected | Id::Verified | Id::TwoSources => {
            m(id).with("package", lib).with("version", "0.2.1")
        }
        Id::LinkedFolder => m(id)
            .with("folder", ".paks/@manybyte/libnes@0.2.1")
            .with("key", "libnes"),
        Id::NoAlternative => m(id)
            .with("package", "libnes")
            .with("place", example(Id::PlaceItem)),
        Id::NotDependency | Id::AllowConflict => m(id).with("package", "libnes"),
        Id::OverrideProfile => m(id).with("field", "profile"),
        Id::OverrideName => m(id).with("field", "pak").with("package", lib),
        Id::AmbiguousDependency => m(id).with("package", lib).with("keys", "old and new"),
        Id::PickDependency => m(id).with("command", "remove"),
        Id::SourceLine => m(id)
            .with("key", "libnes")
            .with("source", "file:../libnes.pak"),
        Id::RenameFork => m(id).with("name", "libnes"),
        Id::AsKey => m(id).with("key", "libnes@0.2"),
        Id::Switched => m(id)
            .with("package", lib)
            .with("version", "0.2.1")
            .with("alias", example(Id::AsKey)),
        Id::Installed => m(id)
            .with("package", lib)
            .with("version", "0.2.1")
            .with("profile", Some(example(Id::WithProfile)))
            .with("was", Some(example(Id::Was)))
            .with("alias", None::<Message>),
        Id::Updated => m(id)
            .with("package", lib)
            .with("version", example(Id::VersionChange))
            .with("source", "../libnes/libnes.pak"),
        Id::Removed => m(id)
            .with("key", "libsnd")
            .with("package", "@manybyte/libsnd")
            .with("version", "1.0.0"),
        Id::Added => m(id)
            .with("key", Some(example(Id::AddedKey)))
            .with("package", lib)
            .with("version", "0.2.1")
            .with("profile", Some(example(Id::WithProfile)))
            .with("source", "../libnes/libnes.pak"),
        Id::Packed => m(id)
            .with("file", "libnes.pak")
            .with("package", lib)
            .with("version", "0.2.1")
            .with("count", 7_usize)
            .with("size", 18_204_u64),
        Id::Unflushed => m(id)
            .with("file", "pak.lock")
            .with("reason", io_reason(ErrorKind::Other)),
        Id::WithProfile | Id::ListedInProfile => m(id).with("profile", "unrom"),
        Id::Was => m(id).with("was", "nrom"),
        Id::VersionChange => m(id).with("was", "0.2.0").with("version", "0.2.1"),
        Id::NotFound => m(id).with("path", "../libnes"),
        Id::CantRead | Id::CantSave | Id::CantRemove => m(id)
            .with("file", ".pak.json")
            .with("reason", io_reason(ErrorKind::PermissionDenied)),
        Id::Damaged | Id::NeedsNewerPak | Id::DeleteAndInstall => m(id).with("file", "pak.lock"),
        Id::InFile => m(id)
            .with("file", "../libnes/.pak.json")
            .with("problem", example(Id::FieldText)),
        Id::NameShape => m(id).with("name", "LibNes").with("example", "@you/libnes"),
        Id::NameTooLong => m(id).with("name", "@shawn/aaaa…").with("count", 64_usize),
        Id::NameDevice => m(id).with("name", "@shawn/con").with("part", "con"),
        Id::FieldText
        | Id::FieldNumber
        | Id::FieldList
        | Id::FieldObject
        | Id::FieldEmpty
        | Id::FieldNotDependency
        | Id::FieldUnknown => m(id).with("field", place_key("description")),
        Id::FieldLike => m(id)
            .with("field", place_key("version"))
            .with("example", "\"1.2.0\""),
        Id::FieldOneLine => m(id)
            .with("field", place_key("description"))
            .with("count", 200_usize),
        Id::FieldNeeds => m(id)
            .with("field", example(Id::PlaceItem))
            .with("other", "\"path\""),
        Id::FieldNotBoth => m(id)
            .with("field", example(Id::PlaceDependency))
            .with("first", "\"pak\"")
            .with("second", "\"path\""),
        Id::FieldTwice => m(id)
            .with("value", "\".lib\"")
            .with("first", "\"lib\"")
            .with("second", "\"obj\""),
        Id::JsonLine => m(id).with("line", 4_usize),
        Id::JsonTwice => m(id).with("line", 7_usize).with("key", "\"name\""),
        Id::BadPath => m(id)
            .with("path", "..\\inc")
            .with("rule", m(Id::RuleBackslash)),
        Id::PlaceKey => place_key("files"),
        Id::PlaceIn => m(id)
            .with("inner", place_key("path"))
            .with("outer", example(Id::PlaceItem)),
        Id::PlaceItem => m(id)
            .with("number", 3_usize)
            .with("outer", place_key("files")),
        Id::AddedKey | Id::PlaceDependency | Id::AddProfile | Id::AddTemplateProfile => {
            m(id).with("key", "libnes")
        }
        Id::PlaceProfile => m(id).with("key", "unrom"),
        Id::LockedMissing | Id::LockedProfile => m(id).with("key", "libsnd"),
        Id::LockedUnused => m(id)
            .with("package", "@manybyte/libsnd")
            .with("version", "1.0.0"),
        Id::LockedChanged
        | Id::TooBig
        | Id::DamagedOrUnsafe
        | Id::FreshCopy
        | Id::Fsnames
        | Id::InstallAllowNames => m(id).with("file", "../libnes/libnes.pak"),
        Id::AddNameVersion => m(id).with("name", "@you/libnes").with("file", ".pak.json"),
        Id::FilesMissing => m(id)
            .with("count", 1_usize)
            .detail(example(Id::MissingFile)),
        Id::MissingFile => m(id)
            .with("path", "lib/libnes.lib")
            .with("listed", m(Id::ListedInFiles)),
        Id::SamePlace => m(id)
            .with("count", 2_usize)
            .with("path", "inc/nes.inc")
            .detail(example(Id::Placed))
            .detail(example(Id::PlacedMoved)),
        Id::Placed => m(id).with("path", "inc/nes.inc"),
        Id::PlacedMoved => m(id)
            .with("path", "src/nes.inc")
            .with("target", "inc/nes.inc"),
        Id::OneFile => m(id).with("paths", list(&["inc/Nes.inc", "inc/nes.inc"], Join::And)),
        Id::DeviceName => m(id).with("path", "inc/aux.inc"),
        Id::FileAndFolder => m(id).with("path", "inc/nes"),
        Id::BadName => m(id).with("path", "inc/nes\u{fffd}.inc"),
        Id::BadPattern => m(id).with("pattern", "\"[a\""),
        Id::LocalFile => m(id)
            .with("package", lib)
            .with("file", "../libgfx/libgfx.pak"),
        Id::BuildIn | Id::FixIn | Id::PackYourself => m(id).with("folder", "../libnes"),
        Id::DependOnRelease => m(id).with("release", "github:manybyte/libgfx@0.1"),
        Id::ScriptAsk => m(id)
            .with("script", "prepack")
            .with("folder", "libnes")
            .with("command", "make lib"),
        Id::ScriptDeclined => m(id).with("script", "prepack"),
        Id::ScriptNeedsApproval => m(id).with("script", "prepack").with("command", "make lib"),
        Id::ScriptCantApprove => m(id).with("parent", "../app's prepack"),
        Id::ScriptFailed => m(id)
            .with("script", "prepack")
            .with("exit", Some(example(Id::ExitCode)))
            .with("command", "make lib"),
        Id::ExitCode => m(id).with("code", 2_usize),
        Id::LocalOnly => m(id).with("source", "github:manybyte/libnes"),
        Id::LinkedTwice
        | Id::NotInstalled
        | Id::InstallPackage
        | Id::NoVersions
        | Id::NameDependency
        | Id::UnusedOverride
        | Id::RemoveOverride
        | Id::PointOverride
        | Id::IgnoredOverrides => m(id).with("package", lib),
        Id::MissingPeer => m(id).with("package", "hud").with("peer", lib),
        Id::HoldsOther => m(id)
            .with("path", "../libnes")
            .with("found", "@manybyte/libgfx")
            .with("wanted", lib),
        Id::NeedsProfile | Id::WhichProfile => m(id)
            .with("package", "libnes")
            .with("profiles", list(&["nrom", "unrom", "mmc1"], Join::Comma)),
        Id::NoProfile => m(id)
            .with("package", "libnes")
            .with("profile", "unorm")
            .with("profiles", list(&["nrom", "unrom"], Join::And)),
        Id::NoProfiles => m(id).with("package", "libnes").with("profile", "unrom"),
        Id::SamePackage => m(id)
            .with(
                "pairs",
                Value::list(
                    [
                        example(Id::KeyIsPackage),
                        m(Id::KeyIsPackage)
                            .with("key", "libnes-fix")
                            .with("package", "@shawn/libnes"),
                    ],
                    Join::And,
                ),
            )
            .with("name", "libnes"),
        Id::SamePackageKeys => m(id)
            .with("keys", list(&["libnes@0.1", "libnes@0.2"], Join::And))
            .with("others", 1_usize)
            .with("package", lib)
            .with("name", "libnes"),
        Id::KeyIsPackage => m(id).with("key", "libnes").with("package", lib),
        Id::InTwoPackages | Id::TwoFiles => m(id)
            .with("path", "nes/sys.inc")
            .with("count", 2_usize)
            .with("advice", example(Id::IncludeInstead)),
        Id::IncludeInstead => m(id).with(
            "choices",
            list(
                &[
                    r#""@manybyte/libnes/nes/sys.inc""#,
                    r#""@acme/nesutil/nes/sys.inc""#,
                ],
                Join::Or,
            ),
        ),
        Id::ReplaceInclude => m(id).with(
            "choices",
            list(
                &[
                    r#"#include "@manybyte/libnes/nes/sys.inc""#,
                    r#"#include "@acme/nesutil/nes/sys.inc""#,
                ],
                Join::Or,
            ),
        ),
        Id::AlsoFolder | Id::FolderElsewhere => m(id)
            .with("path", "nes")
            .with("choices", list(&["@acme/nesx/nes"], Join::Or)),
        Id::Cycle => m(id).with("packages", list(&["libgfx", "sprites"], Join::And)),
        Id::NoVersion => m(id)
            .with("package", "libnes")
            .with("version", "0.5")
            .detail(example(Id::HasVersions)),
        Id::TestVersionOnly => m(id)
            .with("package", "libnes")
            .with("version", "0.3")
            .with("test", "0.3.0-beta.1"),
        Id::NeedsMissingVersion => m(id)
            .with("parent", "libgfx")
            .with("package", "libnes")
            .with("version", "0.5")
            .detail(example(Id::HasVersions)),
        // The newest version libnes has, never the one it lacks.
        Id::OlderOrAsk => m(id)
            .with("parent", "libgfx")
            .with("package", "libnes")
            .with("version", "0.2"),
        Id::AskAuthor => m(id).with("parent", "libgfx"),
        Id::WantDifferent => m(id)
            .with("wanters", list(&["libgfx", "sprites"], Join::And))
            .with("package", "libnes")
            .detail(example(Id::Chain)),
        Id::WantSources => m(id)
            .with("wanters", list(&[".pak.json", "hud"], Join::And))
            .with("package", "libnes"),
        Id::GaveUp => m(id).with("count", 10_000_usize).with("package", "libnes"),
        Id::NoRevision | Id::RevisionAmbiguous => m(id)
            .with("repo", "github:manybyte/libnes")
            .with("revision", "v9.9.9"),
        Id::TagHolds => m(id)
            .with("package", "libnes")
            .with("tag", "v1.2.0")
            .with("version", "1.3.0"),
        Id::UsingOlder => m(id)
            .with("package", "libgfx")
            .with("version", "0.1.4")
            .with("newest", "0.1.5")
            .with("because", Some(example(Id::Because))),
        Id::Because => m(id)
            .with("newest", "0.1.5")
            .with("needs", "libnes")
            .with("requirement", "0.3")
            .with("through", Some(example(Id::Through)))
            .with("other", "sprites")
            .with("other_requirement", "0.2"),
        Id::Through => m(id).with("through", "libppu"),
        Id::BuiltFor => m(id)
            .with("package", "libgfx")
            .with("name", "@shawn/libnes")
            .with("requirement", "0.2.0")
            .with("version", "0.2.1"),
        Id::InBuild => m(id)
            .with("key", "libnes@0.1")
            .with("warning", example(Id::UsingOlder)),
        Id::HasVersions => m(id).with("versions", list(&["0.1.4", "0.2.0", "0.2.1"], Join::And)),
        Id::HasManyVersions => m(id)
            .with("count", 31_usize)
            .with("versions", list(&["2.3.0", "2.3.1", "2.4.0"], Join::And)),
        Id::Chain => m(id)
            .with("chain", "libgfx")
            .with("package", "libnes")
            .with("version", "0.3"),
    }
}

/// The first `{name`, `{name|` or `{name:` left in `text`, a slot nobody filled.
fn unfilled(text: &str) -> Option<&str> {
    text.match_indices('{').find_map(|(start, _)| {
        let rest = &text[start + 1..];
        let name_end = rest.find(|c: char| !(c.is_ascii_lowercase() || c == '_'))?;
        (name_end > 0 && matches!(rest.as_bytes()[name_end], b'}' | b'|' | b':'))
            .then(|| &text[start..start + 2 + name_end])
    })
}

#[test]
fn every_template_fills_every_slot_and_prints_the_catalog() {
    let mut gaps = Vec::new();
    for &id in Id::ALL {
        let text = example(id).render(&ENGLISH);
        println!("{id:?}: {text}");
        if let Some(gap) = unfilled(&text) {
            gaps.push(format!("{id:?}: {gap} in {text}"));
        }
    }
    assert_eq!(gaps, Vec::<String>::new());
}

#[test]
fn keys_of_one_package_read_both_for_two_and_all_for_more() {
    assert_eq!(
        example(Id::SamePackageKeys).to_string(),
        "libnes@0.1 and libnes@0.2 are both @manybyte/libnes, and a build can use only one libnes"
    );
    let three = example(Id::SamePackageKeys)
        .with("keys", list(&["a", "b", "c"], Join::And))
        .with("others", 2_usize);
    assert_eq!(
        three.to_string(),
        "a, b and c are all @manybyte/libnes, and a build can use only one libnes"
    );
}

#[test]
fn the_spec_lines_render_word_for_word() {
    let using = m(Id::UsingOlder)
        .with("package", "libgfx")
        .with("version", "0.1.4")
        .with("newest", "0.1.5")
        .with(
            "because",
            Some(
                m(Id::Because)
                    .with("newest", "0.1.5")
                    .with("needs", "libnes")
                    .with("requirement", "0.3")
                    .with("through", None::<Message>)
                    .with("other", "sprites")
                    .with("other_requirement", "0.2"),
            ),
        );
    let lines = [
        using.to_string(),
        m(Id::WantDifferent)
            .with("wanters", list(&["libgfx", "sprites"], Join::And))
            .with("package", "libnes")
            .to_string(),
        m(Id::AllowConflict).with("package", "libnes").to_string(),
        example(Id::BuiltFor).to_string(),
        m(Id::ListOneInUse).to_string(),
        m(Id::NeedsProfile)
            .with("package", "libnes")
            .with(
                "profiles",
                list(
                    &["nrom", "unrom", "mmc1", "mmc3", "axrom", "m30"],
                    Join::Comma,
                ),
            )
            .to_string(),
        example(Id::TagHolds).to_string(),
        m(Id::Updated)
            .with("package", "@manybyte/libnes")
            .with("version", "0.2.1")
            .with("source", "../libnes")
            .to_string(),
        m(Id::Installed)
            .with("package", "@acme/nesutil")
            .with("version", "1.0.0")
            .with("profile", None::<Message>)
            .with("was", None::<Message>)
            .with("alias", None::<Message>)
            .to_string(),
        m(Id::Installed)
            .with("package", "@manybyte/libnes")
            .with("version", "0.2.1")
            .with("profile", Some(example(Id::WithProfile)))
            .with("was", None::<Message>)
            .with("alias", None::<Message>)
            .to_string(),
        example(Id::InTwoPackages).to_string(),
        example(Id::FolderElsewhere).to_string(),
        m(Id::UpToDate).to_string(),
    ];
    assert_eq!(
        lines,
        [
            "using libgfx 0.1.4, not 0.1.5 (0.1.5 needs libnes 0.3; sprites needs 0.2)",
            "libgfx and sprites want different libnes",
            "one build links one libnes; if one version works for both, install again with --allow-version-conflict",
            "libgfx was built for @shawn/libnes 0.2.0, using 0.2.1",
            "list one of them in \"use\"",
            "libnes needs a profile: nrom, unrom, mmc1, mmc3, axrom, m30",
            "libnes tag v1.2.0 holds version 1.3.0",
            "updated @manybyte/libnes 0.2.1: ../libnes changed",
            "installed @acme/nesutil 1.0.0",
            "installed @manybyte/libnes 0.2.1, profile unrom",
            r#"two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead"#,
            "nes is a folder in another package: write @acme/nesx/nes",
            "up to date",
        ]
    );
}

#[test]
fn the_approved_examples_render_as_approved() {
    assert_eq!(
        example(Id::NotInstalled).to_string(),
        "@manybyte/libnes isn't installed"
    );
    assert_eq!(
        m(Id::InstallPackage)
            .with("package", "@manybyte/libnes@0.2")
            .to_string(),
        "pak install @manybyte/libnes@0.2"
    );
    assert_eq!(
        example(Id::NoVersion).to_string(),
        "libnes has no version 0.5\n  It has 0.1.4, 0.2.0 and 0.2.1."
    );
}

#[test]
fn a_count_picks_one_or_other_and_small_numbers_read_as_words() {
    let one = m(Id::FilesMissing).with("count", 1_usize).to_string();
    let three = m(Id::FilesMissing).with("count", 3_usize).to_string();
    let two = example(Id::TwoFiles).to_string();
    assert_eq!(one, "1 listed file is missing:");
    assert_eq!(three, "3 listed files are missing:");
    assert_eq!(
        two,
        r#"two files have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead"#
    );
}

#[test]
fn a_slot_given_twice_takes_the_last_and_a_number_past_the_words_is_digits() {
    let text = m(Id::TwoFiles)
        .with("path", "a.inc")
        .with("count", 2_usize)
        .with("count", 12_usize)
        .with(
            "advice",
            m(Id::IncludeInstead).with("choices", list(&["x", "y"], Join::Or)),
        )
        .to_string();
    assert_eq!(text, "12 files have a.inc: include x or y instead");
}

#[test]
fn a_missing_slot_shows_as_written_and_a_brace_that_is_no_slot_stays() {
    assert_eq!(m(Id::NotFound).to_string(), "there's no {path}");
    assert_eq!(
        m(Id::FieldObject)
            .with("field", place_key("files"))
            .to_string(),
        "\"files\" should be an object, in { }"
    );
}

#[test]
fn lists_join_with_and_or_or_commas() {
    let items = ["a", "b", "c"];
    let show = |join| m(Id::Placed).with("path", list(&items, join)).to_string();
    assert_eq!(show(Join::And), "a, b and c");
    assert_eq!(show(Join::Or), "a, b or c");
    assert_eq!(show(Join::Comma), "a, b, c");
    assert_eq!(
        m(Id::Placed)
            .with("path", list(&["a"], Join::And))
            .to_string(),
        "a"
    );
}

#[test]
fn a_disk_refusal_reads_as_what_a_person_can_do_about_it() {
    let reasons = [
        ErrorKind::PermissionDenied,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::StorageFull,
        ErrorKind::QuotaExceeded,
        ErrorKind::FileTooLarge,
        ErrorKind::Other,
    ]
    .map(|kind| io_reason(kind).to_string());
    assert_eq!(
        reasons,
        [
            "you don't have permission",
            "you don't have permission",
            "the disk is full",
            "the disk is full",
            "the disk is full",
            "the disk reported an error",
        ]
    );
}

#[test]
fn github_sign_in_messages_give_the_next_step() {
    assert_eq!(
        m(Id::GithubCheckName).to_string(),
        "check the name; if the repo is private, run the command in a terminal to sign in to GitHub, or set GITHUB_TOKEN"
    );
    assert_eq!(
        example(Id::GithubCheckNameSignIn).to_string(),
        "check the name; if the repo is private, sign in with the editor's GitHub login"
    );
    assert_eq!(
        example(Id::GithubCheckUser).to_string(),
        "check the name and that the GitHub user octocat can read the repo"
    );
    assert_eq!(
        example(Id::GithubPasswordRefused).to_string(),
        "GitHub refused the password for octocat"
    );
    assert_eq!(
        m(Id::GithubEnterToken).to_string(),
        "GitHub takes a personal access token as the password; run the command again and enter one"
    );
}
