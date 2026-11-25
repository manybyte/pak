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

use std::collections::BTreeMap;

use super::{DependencyPath, same_names, with_path_dependency};

#[test]
fn same_names_takes_a_term_and_its_list_from_either_side() {
    let mut glossary = BTreeMap::new();
    glossary.insert(
        "lib".to_owned(),
        vec!["libs".to_owned(), "library".to_owned()],
    );
    glossary.insert("axrom".to_owned(), vec!["anrom".to_owned()]);
    assert_eq!(same_names(&glossary, "lib"), ["lib", "libs", "library"]);
    assert_eq!(same_names(&glossary, "library"), ["library", "lib", "libs"]);
    assert_eq!(same_names(&glossary, "anrom"), ["anrom", "axrom"]);
    assert_eq!(same_names(&glossary, "cfg"), ["cfg"]);
}

#[test]
fn readding_a_path_dependency_keeps_its_version_git_and_rev() {
    let text = r#"{
  "pak": 1,
  "dependencies": {
    "@shawn/engine": {
      "path": "../engine",
      "version": "^0.1",
      "git": "https://github.com/shawn/engine",
      "rev": "3f9a2c1",
      "profile": "nrom"
    }
  }
}
"#;
    let path = DependencyPath::parse("../engine2").unwrap();
    assert_eq!(
        with_path_dependency(text, "@shawn/engine", &path, Some("unrom")).unwrap(),
        r#"{
  "pak": 1,
  "dependencies": {
    "@shawn/engine": {
      "path": "../engine2",
      "version": "^0.1",
      "git": "https://github.com/shawn/engine",
      "rev": "3f9a2c1",
      "profile": "unrom"
    }
  }
}
"#
    );
}
