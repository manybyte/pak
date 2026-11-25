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

//! Reading a JSON file field by field, for the manifest and the lockfile: the JSON itself, with no
//! key given twice; the version check that comes first; the problems any field can have; and the
//! path each problem names.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::error::Category;
use serde_json::{Map, Value};

use crate::message::{Id, Message, ToMessage};
use crate::shown::Shown;

/// What joins the parts of a field's path inside pak: a character no key a person writes holds,
/// so a message can tell the parts apart even when a key holds a dot, as `libnes@0.2` does.
const SEPARATOR: char = '\u{1f}';

/// One field that breaks a rule of its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldProblem<K> {
    field: String,
    parts: Vec<String>,
    kind: K,
}

impl<K> FieldProblem<K> {
    pub(crate) fn new(field: &str, kind: K) -> Self {
        Self {
            field: dotted(field),
            parts: parts(field),
            kind,
        }
    }

    /// The field's path, such as `dependencies.libnes.profile`; empty for the whole file.
    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }

    /// What is wrong with the field.
    #[must_use]
    pub fn kind(&self) -> &K {
        &self.kind
    }
}

/// How a file's problems read to a person: where the field is, in words, then what is wrong.
pub(crate) trait Explain {
    /// The problem with the field at `parts`, the keys from the top of the file down. Keys and
    /// the text quoted come from a file anyone can write, so each fills its slot through `Shown`.
    fn explain(&self, parts: &[String]) -> Message;
}

impl<K: Explain> ToMessage for FieldProblem<K> {
    fn to_message(&self) -> Message {
        self.kind.explain(&self.parts)
    }
}

impl<K: Explain> fmt::Display for FieldProblem<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.to_message(), f)
    }
}

/// The path `field` as a person reads it, its parts joined by dots.
pub(crate) fn dotted(field: &str) -> String {
    field.replace(SEPARATOR, ".")
}

/// The keys of the path `field`, from the top of the file down; none for the whole file.
pub(crate) fn parts(field: &str) -> Vec<String> {
    if field.is_empty() {
        Vec::new()
    } else {
        field.split(SEPARATOR).map(str::to_owned).collect()
    }
}

/// `parts` in words, outermost last: `"name"`, `item 4 of "files"`, `"pak" in dependency
/// "libnes"`, and the whole file for none. `named` gives the piece for a key of a top-level
/// object whose keys are names, such as `Id::PlaceDependency` for `dependencies`.
pub(crate) fn place(parts: &[String], named: impl Fn(&str) -> Option<Id>) -> Message {
    let Some((top, mut rest)) = parts.split_first() else {
        return Message::new(Id::WholeFile);
    };
    let mut place = match (named(top), rest.split_first()) {
        (Some(id), Some((key, inner))) => {
            rest = inner;
            Message::new(id).with("key", Shown(key))
        }
        _ => key(top),
    };
    for part in rest {
        place = match part.parse::<usize>() {
            Ok(index) => Message::new(Id::PlaceItem)
                .with("number", index + 1)
                .with("outer", place),
            Err(_) => Message::new(Id::PlaceIn)
                .with("inner", key(part))
                .with("outer", place),
        };
    }
    place
}

/// A key from a file, in quotes.
pub(crate) fn key(key: &str) -> Message {
    Message::new(Id::PlaceKey).with("key", Shown(key))
}

/// What can be wrong with a field of any file: its JSON, its presence, its type or its emptiness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// The text is not JSON, or an object in it gives a key twice.
    Syntax {
        /// The line the problem is on.
        line: usize,
        /// The key given twice, when that is the problem.
        twice: Option<String>,
    },
    /// A required field is absent.
    Missing,
    /// The field holds the wrong JSON type.
    WrongType {
        /// The type the format gives the field.
        expected: &'static str,
    },
    /// A string, list or key that must say something is empty.
    Empty,
}

impl Shape {
    /// The problem with the field at `parts`, which `place` names in words. A missing field is
    /// said of the place that holds it: `item 3 of "files" needs "path"`.
    pub(crate) fn explain(
        &self,
        parts: &[String],
        place: impl Fn(&[String]) -> Message,
    ) -> Message {
        match self {
            Self::Syntax { line, twice: None } => Message::new(Id::JsonLine).with("line", *line),
            Self::Syntax {
                line,
                twice: Some(twice),
            } => Message::new(Id::JsonTwice)
                .with("line", *line)
                .with("key", key(twice)),
            Self::Missing => match parts.split_last() {
                Some((last, parent)) => Message::new(Id::FieldNeeds)
                    .with("field", place(parent))
                    .with("other", key(last)),
                None => Message::new(Id::FieldEmpty).with("field", place(parts)),
            },
            Self::WrongType { expected } => {
                let (id, example) = match *expected {
                    "a string" => (Id::FieldText, None),
                    "an integer" => (Id::FieldNumber, None),
                    "an array" => (Id::FieldList, None),
                    "an object" => (Id::FieldObject, None),
                    "a path or an object" => (Id::FieldLike, Some(r#""lib" or { "path": "lib" }"#)),
                    "a string or an object" => {
                        (Id::FieldLike, Some(r#""main.h" or { "c": "main.h" }"#))
                    }
                    _ => (
                        Id::FieldLike,
                        Some(r#""0.2" or { "pak": "github:owner/repo@0.2" }"#),
                    ),
                };
                let message = Message::new(id).with("field", place(parts));
                match example {
                    Some(example) => message.with("example", example),
                    None => message,
                }
            }
            Self::Empty => Message::new(Id::FieldEmpty).with("field", place(parts)),
        }
    }
}

/// The line JSON text goes wrong on, and the key it gives twice when that is the problem.
fn syntax(error: &serde_json::Error) -> Shape {
    let message = error.to_string();
    let location = format!(" at line {} column {}", error.line(), error.column());
    let twice = (error.classify() == Category::Data)
        .then(|| message.strip_suffix(&location).unwrap_or(&message))
        .and_then(|message| message.strip_prefix(SEPARATOR))
        .map(str::to_owned);
    Shape::Syntax {
        line: error.line(),
        twice,
    }
}

/// Reads `text` as a JSON object whose `version_field` is `version`. Under any other version the
/// rest of the file means nothing to this client, so it is not read.
pub(crate) fn root<K: From<Shape>>(
    text: &str,
    version_field: &str,
    version: u64,
    unsupported: K,
) -> Result<Map<String, Value>, FieldProblem<K>> {
    let whole = |shape: Shape| FieldProblem::new("", shape.into());
    let Unique(value) =
        serde_json::from_str(text).map_err(|error: serde_json::Error| whole(syntax(&error)))?;
    let Value::Object(root) = value else {
        return Err(whole(Shape::WrongType {
            expected: "an object",
        }));
    };
    let kind = match root.get(version_field) {
        Some(value) if value.as_u64() == Some(version) => return Ok(root),
        Some(value) if value.is_i64() || value.is_u64() => unsupported,
        Some(_) => Shape::WrongType {
            expected: "an integer",
        }
        .into(),
        None => Shape::Missing.into(),
    };
    Err(FieldProblem::new(version_field, kind))
}

/// The path of `key` inside the field `parent`, as problems name it: `dependencies.libnes`.
pub(crate) fn join(parent: &str, key: impl fmt::Display) -> String {
    format!("{parent}{SEPARATOR}{key}")
}

/// Walks a file's JSON, noting every problem with its field's path, and every field the file's
/// format doesn't define.
pub(crate) struct Fields<K> {
    /// Every problem, in the order the walk met it.
    pub(crate) problems: Vec<FieldProblem<K>>,
    /// The path of each field the format doesn't define; whether that stops the file is the
    /// file's own rule.
    pub(crate) unknown: Vec<String>,
}

impl<K> Default for Fields<K> {
    fn default() -> Self {
        Self {
            problems: Vec::new(),
            unknown: Vec::new(),
        }
    }
}

impl<K: From<Shape>> Fields<K> {
    pub(crate) fn fail(&mut self, field: &str, kind: impl Into<K>) {
        self.problems.push(FieldProblem::new(field, kind.into()));
    }

    pub(crate) fn check<T>(&mut self, field: &str, result: Result<T, K>) -> Option<T> {
        result.map_err(|kind| self.fail(field, kind)).ok()
    }

    pub(crate) fn unknown(&mut self, field: &str) {
        self.unknown.push(field.to_owned());
    }

    fn typed<'v, T: ?Sized>(
        &mut self,
        field: &str,
        value: Option<&'v T>,
        expected: &'static str,
    ) -> Option<&'v T> {
        if value.is_none() {
            self.fail(field, Shape::WrongType { expected });
        }
        value
    }

    pub(crate) fn string<'v>(&mut self, field: &str, value: &'v Value) -> Option<&'v str> {
        self.typed(field, value.as_str(), "a string")
    }

    /// A string that says something.
    pub(crate) fn text(&mut self, field: &str, value: &Value) -> Option<String> {
        let text = self.string(field, value)?;
        if text.is_empty() {
            self.fail(field, Shape::Empty);
            return None;
        }
        Some(text.to_owned())
    }

    pub(crate) fn object<'v>(
        &mut self,
        field: &str,
        value: &'v Value,
    ) -> Option<&'v Map<String, Value>> {
        self.typed(field, value.as_object(), "an object")
    }

    pub(crate) fn array<'v>(&mut self, field: &str, value: &'v Value) -> Option<&'v [Value]> {
        self.typed(field, value.as_array().map(Vec::as_slice), "an array")
    }
}

/// A JSON value whose objects give each key once. `serde_json` keeps only the last copy of a key,
/// so a file giving one twice would say one thing to pak and another to a person reading it.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueVisitor).map(Self)
    }
}

struct UniqueVisitor;

impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Value, E> {
        // JSON text has no NaN or infinity, so every number it gives has a `Number`.
        Ok(serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Value, E> {
        Ok(Value::String(value.to_owned()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Value, E> {
        Ok(Value::String(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(Unique(value)) = items.next_element()? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = entries.next_key::<String>()? {
            if object.contains_key(&key) {
                // `serde_json` adds the line and column it has reached, just past the key;
                // `syntax` reads the key back after the separator.
                return Err(de::Error::custom(format_args!("{SEPARATOR}{key}")));
            }
            let Unique(value) = entries.next_value()?;
            object.insert(key, value);
        }
        Ok(Value::Object(object))
    }
}
