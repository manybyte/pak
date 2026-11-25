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

//! What reading a manifest reports: problems that stop it, and warnings that don't.

use super::read::MAX_DESCRIPTION;
use super::{NameError, PackageName, PathError};
use crate::fields::{self, Explain, FieldProblem, Shape, key};
use crate::message::{Id, Join, Message, ToMessage, Value, display_as_message};

/// Every problem that stopped a manifest from being read, in the order they appear in it.
pub type Error = crate::problems::Problems<Problem>;

/// One field that breaks a rule of the format.
pub type Problem = FieldProblem<ProblemKind>;

/// What is wrong with a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// What any JSON field can get wrong: its syntax, presence, type or emptiness.
    Shape(Shape),
    /// `pak` names a format version this client doesn't know.
    UnsupportedFormat,
    /// A package name breaks a naming rule: the rule, and the name as written.
    Name(NameError, String),
    /// A path breaks a path rule: the rule, and the path as written.
    Path(PathError, String),
    /// Not a Semantic Versioning 2.0 version.
    // The message, not the `semver::Error`: problems are `Clone + Eq`, and that error is neither.
    Version(String),
    /// Not a version requirement.
    // The message, not the `semver::Error`: problems are `Clone + Eq`, and that error is neither.
    Requirement(String),
    /// Not a well-formed SPDX expression.
    // The message, not the `spdx::ParseError`: problems are `Clone`, and that error isn't.
    License(String),
    /// The description is longer than 200 characters.
    TooLong,
    /// The description has a line break.
    NotOneLine,
    /// A tag has an uppercase letter.
    NotLowercase,
    /// A sub-list sits inside another sub-list.
    NestedList,
    /// A file ending is listed under a second kind.
    EndingUnderTwoKinds {
        /// The ending.
        ending: String,
        /// The kind that listed it first.
        first: String,
    },
    /// A compatibility version is not numbers separated by dots.
    CompatibilityVersion,
    /// A registry `pak` names no version requirement.
    MissingRequirement,
    /// A `github:` source is not `github:owner/repo`.
    GithubRepo,
    /// A `github:` source has both `@requirement` and `#rev`.
    RequirementAndRev,
    /// `version`, `git` or `rev` without `path`.
    NeedsPath,
    /// A dependency object has neither `pak` nor `path`.
    NeedsSource,
    /// A dependency object has both `pak` and `path`.
    TwoSources,
    /// `use` names something not in `dependencies`.
    UnknownDependency,
    /// An override supplies a profile.
    OverrideProfile,
    /// A registry override names a different package than its key.
    OverrideName(PackageName),
}

impl Explain for ProblemKind {
    fn explain(&self, parts: &[String]) -> Message {
        let field = |id| Message::new(id).with("field", place(parts));
        let like = |example: &'static str| field(Id::FieldLike).with("example", example);
        let not_both = |first: Value, second: Value| {
            field(Id::FieldNotBoth)
                .with("first", first)
                .with("second", second)
        };
        match self {
            Self::Shape(shape) => shape.explain(parts, place),
            Self::UnsupportedFormat => {
                Message::new(Id::NeedsNewerPak).with("file", Message::new(Id::WholeFile))
            }
            Self::Name(error, name) => error.explain(name),
            Self::Path(PathError::Empty, _) => field(Id::FieldEmpty),
            Self::Path(error, path) => error.explain(path),
            Self::Version(_) => like("\"1.2.0\""),
            Self::Requirement(_) => like("\"0.2\" or \"1.2.0\""),
            Self::License(_) => like("\"MIT\" or \"MIT OR Apache-2.0\""),
            Self::TooLong | Self::NotOneLine => {
                field(Id::FieldOneLine).with("count", MAX_DESCRIPTION)
            }
            Self::NotLowercase => like("\"nes\""),
            Self::NestedList => like("\"lib/nrom.lib\""),
            Self::EndingUnderTwoKinds { ending, first } => Message::new(Id::FieldTwice)
                .with("value", key(ending))
                .with("first", key(first))
                .with("second", parts.get(1).map(|kind| key(kind))),
            Self::CompatibilityVersion => like("\"ca65@2.19\""),
            Self::MissingRequirement => like("\"@owner/name@1.2\""),
            Self::GithubRepo => like("\"github:owner/repo\""),
            Self::RequirementAndRev => not_both("@0.2".into(), "#a1b2c3".into()),
            Self::NeedsPath => field(Id::FieldNeeds).with("other", key("path")),
            Self::NeedsSource => field(Id::FieldNeeds)
                .with("other", Value::list([key("pak"), key("path")], Join::Or)),
            Self::TwoSources => not_both(key("pak").into(), key("path").into()),
            Self::UnknownDependency => field(Id::FieldNotDependency),
            Self::OverrideProfile => field(Id::OverrideProfile),
            Self::OverrideName(name) => field(Id::OverrideName).with("package", name.to_string()),
        }
    }
}

/// Where the field at `parts` is in a manifest, in words, such as `"pak" in dependency
/// "libnes"`.
fn place(parts: &[String]) -> Message {
    fields::place(parts, |top| match top {
        "dependencies" | "peerDependencies" => Some(Id::PlaceDependency),
        "profiles" => Some(Id::PlaceProfile),
        _ => None,
    })
}

impl From<Shape> for ProblemKind {
    fn from(shape: Shape) -> Self {
        Self::Shape(shape)
    }
}

/// A field worth flagging that doesn't stop the manifest being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    field: String,
    parts: Vec<String>,
    kind: WarningKind,
}

impl Warning {
    pub(super) fn new(field: &str, kind: WarningKind) -> Self {
        Self {
            field: fields::dotted(field),
            parts: fields::parts(field),
            kind,
        }
    }

    /// The field's path, such as `dependencies.libnes.flavor`.
    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Why the field is flagged.
    #[must_use]
    pub fn kind(&self) -> WarningKind {
        self.kind
    }
}

impl ToMessage for Warning {
    fn to_message(&self) -> Message {
        match self.kind {
            WarningKind::UnknownField => {
                Message::new(Id::FieldUnknown).with("field", place(&self.parts))
            }
        }
    }
}

display_as_message!(Warning);

/// Why a field is flagged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// The spec doesn't define the field; publishing rejects it.
    UnknownField,
}
