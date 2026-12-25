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

//! Every line a person reads: a template id, its slots by name, and indented detail lines. The
//! words live in one table per language (`message/english.rs`); code builds messages as data and
//! the host picks the language when it shows them.

use std::fmt;
use std::io::ErrorKind;

mod english;
#[cfg(test)]
mod tests;

/// Declares `Id` with one variant per template and `Id::ALL` listing them, so a table and a test
/// can't miss one.
macro_rules! ids {
    ($($id:ident),* $(,)?) => {
        /// One template in the language tables.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Id {
            $($id),*
        }

        impl Id {
            /// Every template, in table order.
            pub const ALL: &'static [Id] = &[$(Id::$id),*];
        }
    };
}

ids! {
    // Command line.
    NoCommand, UnknownCommand, UnknownOption, ProfileOption,
    Commands, CommandOptions, RunCommand, InstallProfile,
    // pak help.
    Help, HelpInit, HelpCreate, HelpInstall, HelpRemove, HelpUpdate, HelpList, HelpOutdated,
    HelpInfo, HelpWhy, HelpPath, HelpVerify, HelpCheck, HelpIt,
    // Templates.
    Created, TemplateCommit, TemplateSource, TemplateRegistry, TemplateBothRefs,
    TemplateOccupied, TemplateManifest, TemplateEntry, CreateProject,
    // Done lines.
    Wrote, AddedLine, UpToDate, Installed, Updated, Removed, Added, Packed, Unflushed,
    AddedKey, WithProfile, Was, VersionChange, Verified, Switched, AsKey,
    Outdated, SourceChanged, Required, Requirement, Overridden, OverrideSource, Listed, AlreadyListed,
    // Package inspection.
    Inspected, InfoVersions, InfoTags, InfoLicense, InfoProfiles, InfoFiles, InfoProfileFiles,
    InfoNone, NotSpecified, InspectPackage,
    // Files and folders.
    NotFound, CantRead, CantSave, CantRemove, AlreadyExists, Damaged, NeedsNewerPak, InFile,
    NoPermission, DiskFull, DiskError, CantBuild, ThisFolder,
    Init, PointAtPackage, InstallAndCommit, DeleteAndInstall, UpdatePak,
    // Package names.
    NameShape, NameTooLong, NameDevice,
    // .pak.json fields.
    FieldText, FieldNumber, FieldList, FieldObject, FieldEmpty, FieldLike, FieldOneLine,
    FieldNeeds, FieldNotBoth, FieldTwice, FieldNotDependency, FieldUnknown, JsonLine, JsonTwice,
    BadPath,
    PlaceKey, PlaceIn, PlaceItem, PlaceDependency, PlaceProfile, WholeFile,
    RuleBackslash, RuleAbsolute, RuleParent, RuleControl, RuleUntidy,
    // pak install --locked.
    LockedMissing, LockedProfile, LockedUnused, LockedChanged, RunInstall,
    // .pak files.
    TooBig, DamagedOrUnsafe, FreshCopy, Fsnames, InstallAllowNames,
    // Packing and folders.
    NeedsNameVersion, FilesMissing, SamePlace, OneFile, DeviceName, FileAndFolder, BadName,
    BadPattern, LocalFile,
    MissingFile, Placed, PlacedMoved, ListedInFiles, ListedInProfile,
    AddNameVersion, BuildOrPrepack, BuildIn, FixIn, RenameOrAllow, RenameIt, DependOnRelease,
    ReleaseOrAllowLocal,
    // Scripts.
    ScriptAsk, ScriptDeclined, ScriptNeedsApproval, ScriptCantApprove, ScriptFailed, NoAnswer,
    ExitCode, ApproveScript, PackYourself,
    // pak install.
    NotDependency, AmbiguousDependency, PickDependency, TwoSources, SourceLine, RenameFork,
    LocalOnly, NotInstalled, MissingPeer, HoldsOther, NeedsProfile, WhichProfile, NoProfile, NoProfiles,
    SamePackage, SamePackageKeys, InTwoPackages, TwoFiles, IncludeInstead, ReplaceInclude,
    AlsoFolder, FolderElsewhere, Cycle,
    LinkedTwice, LinkedFolder, NoAlternative, KeyIsPackage, GivePath, InstallPackage, NameDependency, AddProfile, AddTemplateProfile, ListOneInUse, RemoveOne,
    // Versions.
    NoVersion, TestVersionOnly, NoVersions, NeedsMissingVersion, WantDifferent, WantSources,
    GaveUp, NoRevision, RevisionAmbiguous, TagHolds, UsingOlder, BuiltFor, InBuild,
    HasVersions, HasManyVersions, Chain, Because, Through, OlderOrAsk, AskAuthor,
    AllowConflict, UnusedOverride, RemoveOverride, PointOverride, IgnoredOverrides, OverrideProfile, OverrideName,
    GithubCheckUser, GithubPasswordRefused, GithubEnterToken,
    GithubConnection, CheckConnection, GithubCheckName, GithubCheckNameSignIn, GithubCheckToken,
    GithubUnauthorized, GithubReplaceToken, GithubRateLimited, GithubSetToken, GithubLimitSignIn,
    GithubWait, GithubNoAccess, GithubNoAccessSignIn, GithubNoAccessToken, GithubStatus, GithubTryLater, GithubNotFound, GithubInvalidRefs, GithubMissingFile, GithubPack,
    TagMustMatch, GithubOwner, GithubAddedBranch, GithubUpdated, GithubBranch, GithubLocked,
    GithubChanged, GithubArchiveMismatch,
}

/// How a list slot joins its items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// `a, b and c`.
    And,
    /// `a, b or c`.
    Or,
    /// `a, b, c`.
    Comma,
    /// `a → b → c`.
    Arrow,
}

/// What fills a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Shown as is; text from a file someone else wrote is escaped by the caller first.
    Text(String),
    /// A count or a size; picks `{slot|one|other}` and `{slot:word}`.
    Number(u64),
    /// Items joined the language's way.
    List(Vec<Value>, Join),
    /// A piece: another template, shown in the same language.
    Message(Box<Message>),
}

impl Value {
    /// `items` joined by `join`.
    pub fn list<T: Into<Value>>(items: impl IntoIterator<Item = T>, join: Join) -> Self {
        Self::List(items.into_iter().map(Into::into).collect(), join)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<u64> for Value {
    fn from(number: u64) -> Self {
        Self::Number(number)
    }
}

impl From<usize> for Value {
    fn from(number: usize) -> Self {
        Self::Number(u64::try_from(number).unwrap_or(u64::MAX))
    }
}

impl From<Message> for Value {
    fn from(message: Message) -> Self {
        Self::Message(Box::new(message))
    }
}

/// An optional piece: nothing at all when absent.
impl From<Option<Message>> for Value {
    fn from(message: Option<Message>) -> Self {
        message.map_or_else(|| Self::Text(String::new()), Self::from)
    }
}

/// A problem or a line that reads as a message.
pub trait ToMessage {
    /// The message, as data; the host picks the language.
    fn to_message(&self) -> Message;
}

/// `Display` for each type, in English, through its [`ToMessage`].
macro_rules! display_as_message {
    ($($type:ty),* $(,)?) => {
        $(
            impl std::fmt::Display for $type {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    std::fmt::Display::fmt(&$crate::message::ToMessage::to_message(self), f)
                }
            }
        )*
    };
}
pub(crate) use display_as_message;

/// One template filled in, with the lines shown indented under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    id: Id,
    slots: Vec<(&'static str, Value)>,
    details: Vec<Message>,
}

impl Message {
    /// The template `id` with no slots filled yet.
    #[must_use]
    pub fn new(id: Id) -> Self {
        Self {
            id,
            slots: Vec::new(),
            details: Vec::new(),
        }
    }

    /// Fills `slot`.
    #[must_use]
    pub fn with(mut self, slot: &'static str, value: impl Into<Value>) -> Self {
        self.slots.push((slot, value.into()));
        self
    }

    /// Adds a line shown indented under this one.
    #[must_use]
    pub fn detail(mut self, detail: Message) -> Self {
        self.details.push(detail);
        self
    }

    /// The template.
    #[must_use]
    pub fn id(&self) -> Id {
        self.id
    }

    /// The same slots and lines, said with another message's wording.
    #[must_use]
    pub fn reworded(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    /// The lines shown indented under this one.
    #[must_use]
    pub fn details(&self) -> &[Message] {
        &self.details
    }

    /// Writes this message's own line, without its details, in `language`.
    ///
    /// # Errors
    ///
    /// Only what `out` returns.
    pub fn write_line(&self, language: &Language, out: &mut impl fmt::Write) -> fmt::Result {
        fill((language.text)(self.id), &self.slots, language, out)
    }

    /// The whole message in `language`: its line, then each detail on a line of its own,
    /// indented two spaces.
    #[must_use]
    pub fn render(&self, language: &Language) -> String {
        let mut text = String::new();
        // Writing to a String can't fail.
        let _ = self.write_line(language, &mut text);
        for detail in &self.details {
            text.push_str("\n  ");
            let _ = detail.write_line(language, &mut text);
        }
        text
    }
}

/// English.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render(&ENGLISH))
    }
}

/// The words of one language: its templates and how it joins lists and says small numbers.
#[derive(Debug, Clone, Copy)]
pub struct Language {
    /// The template of each id.
    pub text: fn(Id) -> &'static str,
    /// Before the last item of a `Join::And` list, spaces included.
    pub and: &'static str,
    /// Before the last item of a `Join::Or` list, spaces included.
    pub or: &'static str,
    /// The words for 0, 1, 2 …; a number past the list is written in digits.
    pub numbers: &'static [&'static str],
}

/// The language pak speaks unless the host picks another.
pub const ENGLISH: Language = Language {
    text: english::text,
    and: " and ",
    or: " or ",
    numbers: &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ],
};

/// Why the disk refused, in words a person can act on.
#[must_use]
pub fn io_reason(kind: ErrorKind) -> Message {
    Message::new(match kind {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Id::NoPermission,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => Id::DiskFull,
        _ => Id::DiskError,
    })
}

/// Writes `template` with each `{slot}`, `{slot|one|other}` and `{slot:word}` filled from
/// `slots`. A slot with no value stays as written, so a gap shows instead of panicking.
fn fill(
    template: &str,
    slots: &[(&'static str, Value)],
    language: &Language,
    out: &mut impl fmt::Write,
) -> fmt::Result {
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.write_str(&rest[..open])?;
        let after = &rest[open + 1..];
        let Some((close, form)) = after
            .find('}')
            .and_then(|close| Form::parse(&after[..close]).map(|form| (close, form)))
        else {
            out.write_char('{')?;
            rest = after;
            continue;
        };
        // The last value given for a slot wins, so a caller can override an earlier one.
        match slots.iter().rev().find(|(name, _)| *name == form.name()) {
            Some((_, value)) => form.write(value, language, out)?,
            None => write!(out, "{{{}}}", &after[..close])?,
        }
        rest = &after[close + 1..];
    }
    out.write_str(rest)
}

/// What a `{…}` in a template asks for.
enum Form<'a> {
    /// `{slot}`: the value.
    Plain(&'a str),
    /// `{slot|one|other}`: `one` when the value is 1, else `other`.
    Count(&'a str, &'a str, &'a str),
    /// `{slot:word}`: the value, a small number as a word.
    Word(&'a str),
}

impl<'a> Form<'a> {
    /// The form inside a `{…}`, or `None` when it names no slot and so is plain text.
    fn parse(inside: &'a str) -> Option<Self> {
        let is_name = |name: &str| {
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        };
        let form = if let Some((name, words)) = inside.split_once('|') {
            let (one, other) = words.split_once('|')?;
            Self::Count(name, one, other)
        } else if let Some((name, "word")) = inside.split_once(':') {
            Self::Word(name)
        } else {
            Self::Plain(inside)
        };
        is_name(form.name()).then_some(form)
    }

    fn name(&self) -> &'a str {
        match self {
            Self::Plain(name) | Self::Count(name, ..) | Self::Word(name) => name,
        }
    }

    fn write(&self, value: &Value, language: &Language, out: &mut impl fmt::Write) -> fmt::Result {
        match (self, value) {
            (Self::Count(_, one, other), _) => {
                let count = match value {
                    Value::Number(number) => Some(*number),
                    Value::List(items, _) => u64::try_from(items.len()).ok(),
                    _ => None,
                };
                out.write_str(if count == Some(1) { one } else { other })
            }
            (Self::Word(_), Value::Number(number)) => {
                match usize::try_from(*number)
                    .ok()
                    .and_then(|n| language.numbers.get(n))
                {
                    Some(word) => out.write_str(word),
                    None => write!(out, "{number}"),
                }
            }
            _ => write_value(value, language, out),
        }
    }
}

/// Writes `value` as a slot shows it.
fn write_value(value: &Value, language: &Language, out: &mut impl fmt::Write) -> fmt::Result {
    match value {
        Value::Text(text) => out.write_str(text),
        Value::Number(number) => write!(out, "{number}"),
        Value::Message(message) => message.write_line(language, out),
        Value::List(items, join) => {
            let separator = match join {
                Join::Arrow => " → ",
                _ => ", ",
            };
            let last = match join {
                Join::And => language.and,
                Join::Or => language.or,
                Join::Comma => ", ",
                Join::Arrow => separator,
            };
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.write_str(if index + 1 == items.len() {
                        last
                    } else {
                        separator
                    })?;
                }
                write_value(item, language, out)?;
            }
            Ok(())
        }
    }
}
