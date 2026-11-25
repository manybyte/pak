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

#![cfg(target_arch = "wasm32")]

use js_sys::{Array, JSON, Object, Reflect, Uint8Array};
use pak_wasm::command::{Adding, start_for_install};
use pak_wasm::manifest::read_manifest;
use pak_wasm::pack::{choose_pack_files, write_pak};
use pak_wasm::paks::{Pak, verify_installed};
use pak_wasm::resolve::{Known, choose_versions};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;

const HELLO: &str = r#"{
  "pak": 1,
  "name": "@shawn/hello",
  "version": "0.1.0",
  "files": ["lib"]
}"#;

const PROJECT: &str = r#"{
  "pak": 1,
  "dependencies": { "hello": { "pak": "file:hello.pak" } }
}"#;

fn json(text: &str) -> JsValue {
    JSON::parse(text).unwrap()
}

fn field(source: &JsValue, key: &str) -> JsValue {
    Reflect::get(source, &JsValue::from_str(key)).unwrap()
}

fn text(source: &JsValue, key: &str) -> String {
    field(source, key).as_string().unwrap()
}

fn file(path: &str, bytes: &[u8]) -> JsValue {
    let file = Object::new();
    Reflect::set(&file, &"path".into(), &path.into()).unwrap();
    Reflect::set(&file, &"bytes".into(), &Uint8Array::from(bytes)).unwrap();
    file.into()
}

fn bytes_of(files: &Array, path: &str) -> Vec<u8> {
    let found = files
        .iter()
        .find(|file| text(file, "path") == path)
        .unwrap();
    field(&found, "bytes")
        .dyn_into::<Uint8Array>()
        .unwrap()
        .to_vec()
}

fn message(error: &JsValue) -> String {
    error.dyn_ref::<js_sys::Error>().unwrap().message().into()
}

#[wasm_bindgen_test]
fn packed_pak_verifies_reads_back_and_chooses_its_version() {
    let entries = json(
        r#"[
          { "path": ".pak.json", "kind": "file" },
          { "path": "lib/hello.lib", "kind": "file" },
          { "path": "notes.txt", "kind": "file" }
        ]"#,
    );
    let chosen = choose_pack_files(HELLO, &entries, false).unwrap();
    let sources: Vec<String> = Array::from(&field(&chosen, "files"))
        .iter()
        .map(|packed| text(&packed, "source"))
        .collect();
    assert_eq!(sources, [".pak.json", "lib/hello.lib"]);

    let files: Array = [
        file(".pak.json", HELLO.as_bytes()),
        file("lib/hello.lib", b"hello"),
    ]
    .into_iter()
    .collect();
    let written = write_pak(&files).unwrap();
    let cksum = text(&written, "cksum");
    assert!(cksum.starts_with("sha256:"));

    let archive = field(&written, "bytes").dyn_into::<Uint8Array>().unwrap();
    let pak = Pak::read(&archive.to_vec(), "hello.pak", false).unwrap();
    assert_eq!(pak.name(), "@shawn/hello");
    assert_eq!(pak.version(), "0.1.0");
    assert_eq!(pak.cksum(), cksum);

    let build = pak.build("hello", None, PROJECT).unwrap();
    let installed = pak.installed_files(&build);
    assert_eq!(bytes_of(&installed, "lib/hello.lib"), b"hello");
    assert!(verify_installed(&installed, "@shawn/hello@0.1.0", Some(cksum.clone()), None).unwrap());
    let different = format!("sha256:{}", "0".repeat(64));
    assert!(
        !verify_installed(
            &installed,
            "@shawn/hello@0.1.0",
            Some(cksum),
            Some(different),
        )
        .unwrap()
    );

    let manifest_text = String::from_utf8(bytes_of(&pak.files(), ".pak.json")).unwrap();
    let read = read_manifest(&manifest_text).unwrap();
    let manifest = field(&read, "manifest");
    assert_eq!(text(&manifest, "name"), "@shawn/hello");
    assert_eq!(text(&manifest, "version"), "0.1.0");

    let mut known = Known::new();
    known
        .add_fixed(
            "hello",
            &json(r#"{ "pak": "file:hello.pak" }"#),
            "0.1.0",
            "@shawn/hello",
            &JsValue::NULL,
        )
        .unwrap();
    let outcome = choose_versions(PROJECT, None, &known, false).unwrap();
    assert_eq!(text(&outcome, "kind"), "chosen");
    let packages = Array::from(&field(&outcome, "packages"));
    assert_eq!(packages.length(), 1);
    assert_eq!(text(&packages.get(0), "name"), "@shawn/hello");
    assert_eq!(text(&packages.get(0), "version"), "0.1.0");
}

#[wasm_bindgen_test]
fn two_files_on_one_place_throw_the_words_pak_it_prints() {
    let manifest = r#"{
      "pak": 1,
      "name": "@shawn/fx",
      "version": "0.1.0",
      "files": [{ "path": "build/out/fx.lib", "to": "lib/fx.lib" }, "lib"]
    }"#;
    let entries = json(
        r#"[
          { "path": ".pak.json", "kind": "file" },
          { "path": "build/out/fx.lib", "kind": "file" },
          { "path": "lib/fx.lib", "kind": "file" }
        ]"#,
    );
    let error = choose_pack_files(manifest, &entries, false).unwrap_err();
    assert_eq!(
        message(&error),
        "2 files would land on lib/fx.lib:\n  build/out/fx.lib (to lib/fx.lib)\n  lib/fx.lib"
    );
    assert!(field(&error, "resolve").is_undefined());
}

#[wasm_bindgen_test]
fn a_missing_profile_throws_the_words_pak_install_prints() {
    let library = r#"{
      "pak": 1,
      "name": "@manybyte/libnes",
      "version": "0.2.1",
      "profiles": {
        "nrom": ["lib/nrom.lib"],
        "unrom": ["lib/unrom.lib"],
        "mmc1": ["lib/mmc1.lib"]
      }
    }"#;
    let files: Array = [
        file(".pak.json", library.as_bytes()),
        file("lib/nrom.lib", b"nrom"),
        file("lib/unrom.lib", b"unrom"),
        file("lib/mmc1.lib", b"mmc1"),
    ]
    .into_iter()
    .collect();
    let pak = Pak::from_files(&files, "libnes").unwrap();
    let project =
        r#"{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2" } } }"#;
    let error = pak.build("libnes", None, project).unwrap_err();
    assert_eq!(message(&error), "libnes needs a profile: nrom, unrom, mmc1");
    assert_eq!(
        text(&error, "resolve"),
        r#"add "profile" to libnes in .pak.json"#
    );
}

#[wasm_bindgen_test]
fn a_profile_on_a_package_without_profiles_throws_the_words_pak_install_prints() {
    let files: Array = [
        file(".pak.json", HELLO.as_bytes()),
        file("lib/hello.lib", b"hello"),
    ]
    .into_iter()
    .collect();
    let pak = Pak::from_files(&files, "hello.pak").unwrap();
    let location = json(r#"{ "kind": "file", "path": "hello.pak" }"#);
    let mut adding = Adding::new();
    adding.add(&pak, &location, "./hello.pak").unwrap();
    let error = adding
        .write(r#"{ "pak": 1 }"#, Some("nes".to_owned()))
        .unwrap_err();
    assert_eq!(
        message(&error),
        "hello has no profiles, so it can't use profile nes"
    );
    assert!(field(&error, "resolve").is_undefined());
}

#[wasm_bindgen_test]
fn install_naming_a_package_where_there_is_no_manifest_starts_the_project_then_adds_it() {
    let start = start_for_install(vec!["./hello.pak".to_owned()], "build/\n").unwrap();
    assert_eq!(text(&start, "gitignore"), "build/\n.paks/\n");
    let lines: Vec<String> = Array::from(&field(&start, "lines"))
        .iter()
        .map(|line| line.as_string().unwrap())
        .collect();
    assert_eq!(lines, ["wrote .pak.json", "added .paks/ to .gitignore"]);

    let files: Array = [
        file(".pak.json", HELLO.as_bytes()),
        file("lib/hello.lib", b"hello"),
    ]
    .into_iter()
    .collect();
    let pak = Pak::from_files(&files, "hello.pak").unwrap();
    let location = json(r#"{ "kind": "file", "path": "hello.pak" }"#);
    let mut adding = Adding::new();
    adding.add(&pak, &location, "./hello.pak").unwrap();
    let added = adding.write(&text(&start, "manifest"), None).unwrap();
    assert_eq!(
        text(&added, "manifest"),
        r#"{
  "pak": 1,
  "files": [
    "include",
    "inc",
    "lib",
    "src",
    "assets",
    "docs",
    "README.md",
    "LICENSE"
  ],
  "dependencies": {
    "hello": {
      "pak": "file:hello.pak"
    }
  }
}
"#
    );
    let lines: Vec<String> = Array::from(&field(&added, "lines"))
        .iter()
        .map(|line| line.as_string().unwrap())
        .collect();
    assert_eq!(lines, ["added hello: @shawn/hello 0.1.0 (hello.pak)"]);
}

#[wasm_bindgen_test]
fn install_naming_nothing_where_there_is_no_manifest_throws_the_words_pak_install_prints() {
    let error = start_for_install(Vec::new(), "").unwrap_err();
    assert_eq!(message(&error), "there's no .pak.json");
    assert_eq!(text(&error, "resolve"), "pak init");
}

#[wasm_bindgen_test]
fn a_browser_build_replaces_an_aliased_transitive_dependency() {
    let mut known = Known::new();
    known
        .add_fixed(
            "driver",
            &json(r#"{"pak":"file:driver.pak"}"#),
            "1.0.0",
            "@acme/driver",
            &json(r#"{"sound":{"pak":"@acme/sound@1"}}"#),
        )
        .unwrap();
    known
        .add_fixed(
            "@acme/sound",
            &json(r#"{"path":"patches/sound"}"#),
            "1.1.0",
            "@acme/sound",
            &JsValue::NULL,
        )
        .unwrap();

    let project = r#"{"pak":1,"dependencies":{"driver":{"pak":"file:driver.pak"}},
        "overrides":{"@acme/sound":{"path":"patches/sound"}}}"#;
    let outcome = choose_versions(project, None, &known, false).unwrap();
    assert_eq!(text(&outcome, "kind"), "chosen");
    let packages = Array::from(&field(&outcome, "packages"));
    assert_eq!(packages.length(), 2);
    let sound = packages
        .iter()
        .find(|pak| text(pak, "name") == "@acme/sound")
        .unwrap();
    assert_eq!(text(&sound, "version"), "1.1.0");
    assert_eq!(
        text(&field(&sound, "origin"), "source"),
        "path:patches/sound"
    );
}
