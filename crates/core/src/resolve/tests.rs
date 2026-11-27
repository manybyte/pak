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

use semver::Version;

use super::{Choice, Error, Known, Need, Origin, Outcome, Problem, Release, choose};
use crate::lock::{self, Lock};
use crate::manifest::{self, GithubRepo, Manifest, PackageName};

fn version(text: &str) -> Version {
    Version::parse(text).expect("test version is valid")
}

fn origin(text: &str) -> Origin {
    match text.strip_prefix("github:") {
        Some(repo) => Origin::Github(GithubRepo::parse(repo).expect("test repo is valid")),
        None => Origin::Registry(PackageName::parse(text).expect("test name is valid")),
    }
}

fn manifest(text: &str) -> Manifest {
    manifest::parse(text).expect("test manifest reads").manifest
}

/// Every version a test's registry and GitHub hold, with what each one depends on.
struct World {
    packages: BTreeMap<Origin, Vec<(Version, Release)>>,
    yanked: Vec<(Origin, Version)>,
    releases_asked: usize,
}

impl World {
    /// `(origin, version, its dependencies as .pak.json writes them)`.
    fn new(packages: &[(&str, &str, &str)]) -> Self {
        let mut world = BTreeMap::<Origin, Vec<(Version, Release)>>::new();
        for (source, number, dependencies) in packages {
            let origin = origin(source);
            let name = match &origin {
                Origin::Registry(name) => name.clone(),
                Origin::Fixed(_) => unreachable!("World holds registry releases and tags"),
                Origin::Github(repo) => {
                    PackageName::parse(&format!("@{}/{}", repo.owner(), repo.name()))
                        .expect("test repo makes a name")
                }
            };
            let dependencies = manifest(&format!(
                r#"{{ "pak": 1, "dependencies": {dependencies} }}"#
            ))
            .dependencies;
            world.entry(origin).or_default().push((
                version(number),
                Release {
                    name,
                    dependencies,
                    has_overrides: false,
                },
            ));
        }
        Self {
            packages: world,
            yanked: Vec::new(),
            releases_asked: 0,
        }
    }

    /// Marks a version yanked: the registry stops listing it but still serves it.
    fn yank(mut self, source: &str, number: &str) -> Self {
        self.yanked.push((origin(source), version(number)));
        self
    }

    fn answer(&mut self, need: Need, known: &mut Known) {
        match need {
            Need::Versions(origin) => {
                let (yanked, versions): (Vec<Version>, Vec<Version>) = self
                    .packages
                    .get(&origin)
                    .into_iter()
                    .flatten()
                    .map(|(number, _)| number.clone())
                    .partition(|number| self.yanked.contains(&(origin.clone(), number.clone())));
                known.add_versions(origin, versions, yanked);
            }
            Need::Name(source, number) => {
                let name = self.packages[&source]
                    .iter()
                    .find(|(v, _)| *v == number)
                    .unwrap()
                    .1
                    .name
                    .clone();
                known.add_name(source, name);
            }
            Need::Release(origin, number) => {
                self.releases_asked += 1;
                let release = self.packages[&origin]
                    .iter()
                    .find(|(each, _)| *each == number)
                    .map(|(_, release)| release.clone())
                    .expect("choosing asks only for versions it was told exist");
                known.add_release(origin, number, release);
            }
        }
    }
}

impl World {
    /// Everything the world holds, as a caller that fetched it all up front knows it.
    fn known(&mut self) -> Known {
        let needs: Vec<Need> = self
            .packages
            .iter()
            .flat_map(|(origin, releases)| {
                std::iter::once(Need::Versions(origin.clone())).chain(
                    releases
                        .iter()
                        .map(|(number, _)| Need::Release(origin.clone(), number.clone())),
                )
            })
            .collect();
        let mut known = Known::default();
        for need in needs {
            self.answer(need, &mut known);
        }
        known
    }
}

/// Runs `choose` the way a caller does: answering what it needs until it chooses or fails.
fn run(project: &str, lock: Option<&Lock>, world: &mut World) -> Result<Choice, Error> {
    let project = manifest(project);
    let mut known = Known::default();
    for _ in 0..200 {
        match choose(&project, lock, &known)? {
            Outcome::Chosen(choice) => return Ok(choice),
            Outcome::Need(needs) => {
                assert!(!needs.is_empty(), "a need names something");
                for need in needs {
                    world.answer(need, &mut known);
                }
            }
        }
    }
    panic!("choosing never finished");
}

fn chosen(choice: &Choice) -> Vec<String> {
    choice
        .packages
        .values()
        .map(|package| format!("{} {}", package.name, package.version))
        .collect()
}

fn beside(choice: &Choice) -> Vec<String> {
    choice
        .beside
        .iter()
        .map(|(_, package)| format!("{} {}", package.name, package.version))
        .collect()
}

fn keys(choice: &Choice) -> Vec<String> {
    choice
        .keys
        .iter()
        .map(|(key, (origin, version))| format!("{key} {origin} {version}"))
        .collect()
}

fn warnings(choice: &Choice) -> Vec<String> {
    choice.warnings.iter().map(ToString::to_string).collect()
}

fn libnes() -> World {
    World::new(&[
        ("@manybyte/libnes", "0.1.4", "{}"),
        ("@manybyte/libnes", "0.2.0", "{}"),
        ("@manybyte/libnes", "0.2.1", "{}"),
        ("@manybyte/libnes", "0.3.0-beta.1", "{}"),
    ])
}

/// Story 23's repos: libgfx built against libnes 0.2.0 exactly, sprites against 0.2.1.
fn libgfx_and_sprites() -> World {
    World::new(&[
        ("github:manybyte/libnes", "0.1.4", "{}"),
        ("github:manybyte/libnes", "0.2.0", "{}"),
        ("github:manybyte/libnes", "0.2.1", "{}"),
        (
            "github:manybyte/libgfx",
            "0.1.0",
            r#"{ "libnes": { "pak": "github:manybyte/libnes@=0.2.0" } }"#,
        ),
        (
            "github:manybyte/sprites",
            "0.3.0",
            r#"{ "libnes": { "pak": "github:manybyte/libnes@=0.2.1" } }"#,
        ),
    ])
}

/// libnes 0.1.4 and 0.2.1, each built against its own chr.
fn libnes_and_chr() -> World {
    World::new(&[
        ("@manybyte/chr", "1.0.0", "{}"),
        ("@manybyte/chr", "2.0.0", "{}"),
        ("@manybyte/libnes", "0.1.4", r#"{ "@manybyte/chr": "1" }"#),
        ("@manybyte/libnes", "0.2.1", r#"{ "@manybyte/chr": "2" }"#),
    ])
}

/// Story 26's repos: manybyte's libnes, shawn's fork of it renamed `@shawn/libnes`, and hud,
/// which wants manybyte's.
fn libnes_and_its_fork() -> World {
    World::new(&[
        ("github:manybyte/libnes", "0.2.1", "{}"),
        ("github:shawn/libnes", "0.2.2", "{}"),
        (
            "github:manybyte/hud",
            "0.1.0",
            r#"{ "libnes": { "pak": "github:manybyte/libnes@0.2" } }"#,
        ),
    ])
}

const LIBGFX_AND_SPRITES: &str = r#"{
    "pak": 1,
    "dependencies": {
        "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
        "libgfx": { "pak": "github:manybyte/libgfx@0.1" },
        "sprites": { "pak": "github:manybyte/sprites@0.3" }
    }
}"#;

#[test]
fn the_newest_version_a_requirement_accepts_is_chosen() {
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.2" } }"#,
        None,
        &mut libnes(),
    )
    .expect("libnes 0.2 exists");
    assert_eq!(chosen(&choice), ["@manybyte/libnes 0.2.1"]);
    assert_eq!(choice.warnings.len(), 0);
}

#[test]
fn a_prerelease_is_chosen_only_when_the_requirement_names_one() {
    let error = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.3" } }"#,
        None,
        &mut libnes(),
    )
    .expect_err("0.3 matches no release");
    assert_eq!(
        error.to_string(),
        "libnes 0.3 is only out as a test version, 0.3.0-beta.1"
    );
    let [Problem::NoMatch { prerelease, .. }] = error.problems() else {
        panic!("expected no match, got {error:?}");
    };
    assert_eq!(*prerelease, Some(version("0.3.0-beta.1")));

    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.3.0-beta.1" } }"#,
        None,
        &mut libnes(),
    )
    .expect("the beta is named");
    assert_eq!(chosen(&choice), ["@manybyte/libnes 0.3.0-beta.1"]);
}

#[test]
fn a_requirement_no_tag_meets_names_the_versions_there_are() {
    let error = run(
        r#"{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.5" } } }"#,
        None,
        &mut libgfx_and_sprites(),
    )
    .expect_err("no 0.5 tag");
    assert_eq!(
        error.to_string(),
        "libnes has no version 0.5\n\x20 It has 0.1.4, 0.2.0 and 0.2.1."
    );
    assert_eq!(
        error.problems()[0].resolve().map(|step| step.to_string()),
        Some("pak install github:manybyte/libnes@0.2".to_owned())
    );
    let [
        Problem::NoMatch {
            versions,
            prerelease,
            ..
        },
    ] = error.problems()
    else {
        panic!("expected no match, got {error:?}");
    };
    assert_eq!(
        *versions,
        [version("0.1.4"), version("0.2.0"), version("0.2.1")]
    );
    assert_eq!(*prerelease, None);
}

#[test]
fn a_repo_with_no_version_tags_says_so() {
    let error = run(
        r#"{ "pak": 1, "dependencies": { "libsnd": { "pak": "github:manybyte/libsnd@1" } } }"#,
        None,
        &mut libgfx_and_sprites(),
    )
    .expect_err("libsnd has no tags");
    assert_eq!(
        error.to_string(),
        "github:manybyte/libsnd has no versions yet"
    );
    // `pak install github:manybyte/libsnd` would fail the same way, so there is no next step.
    assert_eq!(error.problems()[0].resolve(), None);
}

#[test]
fn a_locked_version_is_kept_while_its_requirement_still_accepts_it() {
    let lock = lock::parse(&format!(
        r#"{{ "lockVersion": 1, "packages": {{ "@manybyte/libnes@0.2.0": {{ "source": "registry", "cksum": "sha256:{}" }} }} }}"#,
        "a".repeat(64)
    ))
    .expect("test lockfile reads");

    let kept = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.2" } }"#,
        Some(&lock),
        &mut libnes(),
    )
    .expect("0.2.0 still fits");
    assert_eq!(chosen(&kept), ["@manybyte/libnes 0.2.0"]);
    assert_eq!(kept.warnings.len(), 0);

    let moved = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.1" } }"#,
        Some(&lock),
        &mut libnes(),
    )
    .expect("0.1 exists");
    assert_eq!(chosen(&moved), ["@manybyte/libnes 0.1.4"]);
}

#[test]
fn a_chosen_versions_own_dependencies_are_chosen_too() {
    let mut world = World::new(&[
        ("@manybyte/libnes", "0.2.0", "{}"),
        ("@manybyte/libnes", "0.2.1", "{}"),
        (
            "@manybyte/libgfx",
            "0.1.0",
            r#"{ "@manybyte/libnes": "0.2" }"#,
        ),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libgfx": "0.1" } }"#,
        None,
        &mut world,
    )
    .expect("libgfx and libnes fit");
    assert_eq!(
        chosen(&choice),
        ["@manybyte/libgfx 0.1.0", "@manybyte/libnes 0.2.1"]
    );
}

#[test]
fn an_older_version_is_chosen_when_the_newest_conflicts_and_a_warning_says_why() {
    let mut world = World::new(&[
        ("@manybyte/libnes", "0.2.1", "{}"),
        ("@manybyte/libnes", "0.3.0", "{}"),
        (
            "@manybyte/libgfx",
            "0.1.4",
            r#"{ "@manybyte/libnes": "0.2" }"#,
        ),
        (
            "@manybyte/libgfx",
            "0.1.5",
            r#"{ "@manybyte/libnes": "0.3" }"#,
        ),
        (
            "@manybyte/sprites",
            "0.3.0",
            r#"{ "@manybyte/libnes": "0.2" }"#,
        ),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libgfx": "0.1", "@manybyte/sprites": "0.3" } }"#,
        None,
        &mut world,
    )
    .expect("libgfx 0.1.4 fits");
    assert_eq!(
        chosen(&choice),
        [
            "@manybyte/libgfx 0.1.4",
            "@manybyte/libnes 0.2.1",
            "@manybyte/sprites 0.3.0"
        ]
    );
    assert_eq!(
        warnings(&choice),
        ["using libgfx 0.1.4, not 0.1.5 (0.1.5 needs libnes 0.3; sprites needs 0.2)"]
    );
}

#[test]
fn a_conflict_names_each_chain_that_wants_the_package() {
    let error = run(LIBGFX_AND_SPRITES, None, &mut libgfx_and_sprites())
        .expect_err("libgfx and sprites want different libnes");
    assert_eq!(
        error.to_string(),
        "libgfx and sprites want different libnes\n\
         \x20 libgfx → @manybyte/libnes 0.2.0\n\
         \x20 sprites → @manybyte/libnes 0.2.1"
    );
    let [problem @ Problem::Conflict { package, .. }] = error.problems() else {
        panic!("expected a conflict, got {error:?}");
    };
    assert_eq!(package.to_string(), "@manybyte/libnes");
    assert_eq!(
        problem.resolve().map(|step| step.to_string()),
        Some(
            "one build links one libnes; if one version works for both, install again with --allow-version-conflict"
                .to_owned()
        )
    );
}

#[test]
fn an_allowed_conflict_takes_the_projects_pick_and_warns_for_each_package_built_for_another() {
    let project = LIBGFX_AND_SPRITES.replace(
        "\n    }\n}",
        "\n    },\n    \"allowConflicts\": [\"@manybyte/libnes\"]\n}",
    );
    let choice = run(&project, None, &mut libgfx_and_sprites()).expect("the conflict is allowed");
    assert_eq!(
        chosen(&choice),
        [
            "@manybyte/libgfx 0.1.0",
            "@manybyte/libnes 0.2.1",
            "@manybyte/sprites 0.3.0"
        ]
    );
    assert_eq!(
        warnings(&choice),
        ["libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1"]
    );
}

#[test]
fn an_allowed_conflict_the_project_picks_no_version_for_still_fails() {
    let project = r#"{
        "pak": 1,
        "dependencies": {
            "libgfx": { "pak": "github:manybyte/libgfx@0.1" },
            "sprites": { "pak": "github:manybyte/sprites@0.3" }
        },
        "allowConflicts": ["@manybyte/libnes"]
    }"#;
    let error = run(project, None, &mut libgfx_and_sprites()).expect_err("no pick to use");
    assert_eq!(
        error.to_string(),
        "libgfx and sprites want different libnes\n\
         \x20 libgfx → @manybyte/libnes 0.2.0\n\
         \x20 sprites → @manybyte/libnes 0.2.1"
    );
}

#[test]
fn every_candidate_installs_with_its_own_dependencies_and_the_build_links_the_one_use_lists() {
    let both = r#"{
        "pak": 1,
        "dependencies": {
            "libnes@0.1": { "pak": "@manybyte/libnes@0.1", "profile": "unrom" },
            "libnes@0.2": { "pak": "@manybyte/libnes@0.2", "profile": "unrom" }
        }
    }"#;
    let error = run(both, None, &mut libnes_and_chr()).expect_err("no use");
    assert_eq!(
        error.to_string(),
        "libnes@0.1 and libnes@0.2 are both @manybyte/libnes, and a build can use only one libnes"
    );

    let using = both.replace("\n    }", ",\n        \"use\": [\"libnes@0.2\"]\n    }");
    let choice = run(&using, None, &mut libnes_and_chr()).expect("use picks one");
    assert_eq!(
        chosen(&choice),
        ["@manybyte/chr 2.0.0", "@manybyte/libnes 0.2.1"]
    );
    assert_eq!(
        beside(&choice),
        ["@manybyte/chr 1.0.0", "@manybyte/libnes 0.1.4"]
    );
    assert_eq!(
        keys(&choice),
        [
            "libnes@0.1 @manybyte/libnes 0.1.4",
            "libnes@0.2 @manybyte/libnes 0.2.1"
        ]
    );
}

#[test]
fn two_owners_packages_of_one_name_are_candidates_and_the_build_links_the_one_use_lists() {
    let both = r#"{
        "pak": 1,
        "dependencies": {
            "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
            "libnes-fix": { "pak": "github:shawn/libnes@0.2", "profile": "unrom" }
        }
    }"#;
    let error = run(both, None, &mut libnes_and_its_fork()).expect_err("no use");
    assert_eq!(
        error.to_string(),
        "libnes is @manybyte/libnes and libnes-fix is @shawn/libnes, and a build can use only one libnes"
    );

    let using = both.replace("\n    }", ",\n        \"use\": [\"libnes-fix\"]\n    }");
    let choice = run(&using, None, &mut libnes_and_its_fork()).expect("use picks the fork");
    assert_eq!(chosen(&choice), ["@shawn/libnes 0.2.2"]);
    assert_eq!(beside(&choice), ["@manybyte/libnes 0.2.1"]);
}

#[test]
fn a_dependency_wanting_another_owners_package_of_the_same_name_takes_the_one_use_lists() {
    let project = r#"{ "pak": 1, "dependencies": {
        "libnes-fix": { "pak": "github:shawn/libnes@0.2" },
        "hud": { "pak": "github:manybyte/hud@0.1" }
    } }"#;
    let error =
        run(project, None, &mut libnes_and_its_fork()).expect_err("one build links one libnes");
    assert_eq!(
        error.to_string(),
        ".pak.json and hud want libnes from different sources\n\
         \x20 .pak.json → github:shawn/libnes 0.2\n\
         \x20 hud → github:manybyte/libnes 0.2"
    );

    let using = project.replace(" } }", " }, \"use\": [\"libnes-fix\"] }");
    let choice = run(&using, None, &mut libnes_and_its_fork()).expect("use settles libnes");
    assert_eq!(
        chosen(&choice),
        ["@manybyte/hud 0.1.0", "@shawn/libnes 0.2.2"]
    );
}

#[test]
fn it_asks_for_every_package_list_it_is_missing_at_once() {
    let project = manifest(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libgfx": "0.1", "@manybyte/sprites": "0.3" } }"#,
    );
    let Ok(Outcome::Need(needs)) = choose(&project, None, &Known::default()) else {
        panic!("nothing is known yet");
    };
    assert_eq!(
        needs,
        [
            Need::Versions(origin("@manybyte/libgfx")),
            Need::Versions(origin("@manybyte/sprites"))
        ]
    );
}

#[test]
fn a_conflict_deep_in_the_graph_does_not_retry_packages_with_no_part_in_it() {
    // Ten packages of twenty versions each come first. Retrying their versions in turn would
    // take 20^10 tries; jumping back to the packages in the conflict takes none.
    let mut packages: Vec<(String, String, &str)> = (0..10)
        .flat_map(|package| {
            (0..20).map(move |minor| (format!("@t/p{package}"), format!("1.{minor}.0"), "{}"))
        })
        .collect();
    packages.extend([
        (
            "@t/a".to_owned(),
            "1.0.0".to_owned(),
            r#"{ "@t/c": "=1.0.0" }"#,
        ),
        (
            "@t/b".to_owned(),
            "1.0.0".to_owned(),
            r#"{ "@t/c": "=2.0.0" }"#,
        ),
        ("@t/c".to_owned(), "1.0.0".to_owned(), "{}"),
        ("@t/c".to_owned(), "2.0.0".to_owned(), "{}"),
    ]);
    let borrowed: Vec<(&str, &str, &str)> = packages
        .iter()
        .map(|(name, number, dependencies)| (name.as_str(), number.as_str(), *dependencies))
        .collect();
    let mut world = World::new(&borrowed);
    let project = r#"{ "pak": 1, "dependencies": {
        "@t/p0": "1", "@t/p1": "1", "@t/p2": "1", "@t/p3": "1", "@t/p4": "1",
        "@t/p5": "1", "@t/p6": "1", "@t/p7": "1", "@t/p8": "1", "@t/p9": "1",
        "@t/a": "1", "@t/b": "1"
    } }"#;
    let error = run(project, None, &mut world).expect_err("a and b want different c");
    assert_eq!(
        error.to_string(),
        "a and b want different c\n\x20 a → @t/c 1.0.0\n\x20 b → @t/c 2.0.0"
    );
    assert_eq!(world.releases_asked, 12);
}

#[test]
fn a_version_whose_dependency_cannot_fit_gives_way_to_an_older_one_without_it() {
    // b 1.1.0 needs x, and every x needs an a the project rules out; b 1.0.0 needs no x.
    let mut world = World::new(&[
        ("@t/a", "1.0.0", "{}"),
        ("@t/b", "1.0.0", "{}"),
        ("@t/b", "1.1.0", r#"{ "@t/x": "1" }"#),
        ("@t/x", "1.0.0", r#"{ "@t/a": "=2.0.0" }"#),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@t/a": "1", "@t/b": "1" } }"#,
        None,
        &mut world,
    )
    .expect("b 1.0.0 fits");
    assert_eq!(chosen(&choice), ["@t/a 1.0.0", "@t/b 1.0.0"]);
    assert_eq!(
        warnings(&choice),
        ["using b 1.0.0, not 1.1.0 (1.1.0 needs a 2.0.0 through x; .pak.json needs 1)"]
    );
}

#[test]
fn a_conflict_with_a_version_already_chosen_names_both_sides() {
    let mut world = World::new(&[
        ("@manybyte/libnes", "0.2.1", "{}"),
        ("@manybyte/libnes", "0.3.0", "{}"),
        (
            "@manybyte/libgfx",
            "0.1.5",
            r#"{ "@manybyte/libnes": "0.3" }"#,
        ),
    ]);
    let error = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.2", "@manybyte/libgfx": "0.1" } }"#,
        None,
        &mut world,
    )
    .expect_err("the project and libgfx want different libnes");
    assert_eq!(
        error.to_string(),
        ".pak.json and libgfx want different libnes\n\
         \x20 .pak.json → @manybyte/libnes 0.2\n\
         \x20 libgfx → @manybyte/libnes 0.3"
    );
}

#[test]
fn a_failure_names_requirements_no_version_meets_not_ones_an_older_version_met() {
    // a needs c 1.1.0, which needs a d that doesn't exist; c 1.0.0 fits d but not a.
    let mut world = World::new(&[
        ("@t/d", "1.0.0", "{}"),
        ("@t/c", "1.0.0", "{}"),
        ("@t/c", "1.1.0", r#"{ "@t/d": "=2.0.0" }"#),
        ("@t/a", "1.0.0", r#"{ "@t/c": "=1.1.0" }"#),
    ]);
    let error = run(
        r#"{ "pak": 1, "dependencies": { "@t/d": "1", "@t/c": "1", "@t/a": "1" } }"#,
        None,
        &mut world,
    )
    .expect_err("no d 2.0.0");
    assert_eq!(
        error.to_string(),
        "c needs d 2.0.0, but d has no version 2.0.0 yet\n\x20 It has 1.0.0."
    );
    assert_eq!(
        error.problems()[0].resolve().map(|step| step.to_string()),
        Some("use an older c that works with d 1.0, or ask c's author".to_owned())
    );
}

#[test]
fn a_package_wanting_a_version_of_one_with_no_release_says_to_ask_its_author() {
    let mut world = World::new(&[
        ("@t/d", "2.0.0-beta.1", "{}"),
        ("@t/a", "1.0.0", r#"{ "@t/d": "=2.0.0" }"#),
    ]);
    let error = run(
        r#"{ "pak": 1, "dependencies": { "@t/a": "1" } }"#,
        None,
        &mut world,
    )
    .expect_err("no d 2.0.0");
    assert_eq!(
        error.to_string(),
        "a needs d 2.0.0, but d has no version 2.0.0 yet\n\x20 It has 2.0.0-beta.1."
    );
    assert_eq!(
        error.problems()[0].resolve().map(|step| step.to_string()),
        Some("ask a's author".to_owned())
    );
}

#[test]
fn one_package_from_the_registry_and_github_installs_both_and_links_the_one_use_lists() {
    let world = || {
        World::new(&[
            ("@manybyte/libnes", "0.2.1", "{}"),
            ("github:manybyte/libnes", "0.2.0", "{}"),
        ])
    };
    let both = r#"{
        "pak": 1,
        "dependencies": {
            "@manybyte/libnes": "0.2",
            "libnes-git": { "pak": "github:manybyte/libnes@0.2" }
        }
    }"#;
    let error = run(both, None, &mut world()).expect_err("no use");
    assert_eq!(
        error.to_string(),
        "@manybyte/libnes and libnes-git are both @manybyte/libnes, and a build can use only one libnes"
    );

    let using = both.replace("\n    }", ",\n        \"use\": [\"libnes-git\"]\n    }");
    let choice = run(&using, None, &mut world()).expect("use picks one");
    assert_eq!(chosen(&choice), ["@manybyte/libnes 0.2.0"]);
    assert_eq!(beside(&choice), ["@manybyte/libnes 0.2.1"]);
    assert_eq!(
        keys(&choice),
        [
            "@manybyte/libnes @manybyte/libnes 0.2.1",
            "libnes-git github:manybyte/libnes 0.2.0"
        ]
    );
}

#[test]
fn a_key_an_error_quotes_has_its_control_characters_escaped() {
    let project = r#"{
        "pak": 1,
        "dependencies": {
            "a\u001b[2J": { "pak": "@manybyte/libnes@0.2" },
            "b": { "pak": "@manybyte/libnes@0.2" }
        }
    }"#;
    let error = run(project, None, &mut libnes()).expect_err("no use");
    assert_eq!(
        error.to_string(),
        "a\\u{1b}[2J and b are both @manybyte/libnes, and a build can use only one libnes"
    );
}

#[test]
fn every_version_pak_lock_pins_is_kept_even_once_yanked() {
    let lock = lock::parse(&format!(
        r#"{{ "lockVersion": 1, "packages": {{
            "@manybyte/libnes@0.1.4": {{ "source": "registry", "cksum": "sha256:{0}" }},
            "@manybyte/libnes@0.2.0": {{ "source": "registry", "cksum": "sha256:{0}" }}
        }} }}"#,
        "a".repeat(64)
    ))
    .expect("test lockfile reads");
    let world = || {
        World::new(&[
            ("@manybyte/libnes", "0.1.4", "{}"),
            ("@manybyte/libnes", "0.1.5", "{}"),
            ("@manybyte/libnes", "0.2.0", "{}"),
            ("@manybyte/libnes", "0.2.1", "{}"),
        ])
        .yank("@manybyte/libnes", "0.2.0")
    };

    for (requirement, kept) in [("0.1", "0.1.4"), ("0.2", "0.2.0")] {
        let choice = run(
            &format!(
                r#"{{ "pak": 1, "dependencies": {{ "@manybyte/libnes": "{requirement}" }} }}"#
            ),
            Some(&lock),
            &mut world(),
        )
        .expect("the pinned version fits");
        assert_eq!(chosen(&choice), [format!("@manybyte/libnes {kept}")]);
        assert_eq!(choice.warnings.len(), 0);
    }
}

#[test]
fn it_asks_for_the_release_each_package_tries_first_at_once() {
    let project = manifest(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libgfx": "0.1", "@manybyte/sprites": "0.3" } }"#,
    );
    let mut known = Known::default();
    known.add_versions(
        origin("@manybyte/libgfx"),
        vec![version("0.1.0")],
        Vec::new(),
    );
    known.add_versions(
        origin("@manybyte/sprites"),
        vec![version("0.3.0")],
        Vec::new(),
    );
    let Ok(Outcome::Need(needs)) = choose(&project, None, &known) else {
        panic!("no release is known yet");
    };
    assert_eq!(
        needs,
        [
            Need::Release(origin("@manybyte/libgfx"), version("0.1.0")),
            Need::Release(origin("@manybyte/sprites"), version("0.3.0"))
        ]
    );
}

#[test]
fn a_dependency_wanting_a_package_the_project_takes_from_another_source_fails() {
    let mut world = World::new(&[
        ("@manybyte/libnes", "0.2.0", "{}"),
        ("@manybyte/libnes", "0.2.1", "{}"),
        ("github:manybyte/libnes", "0.2.0", "{}"),
        (
            "github:manybyte/libgfx",
            "0.1.0",
            r#"{ "libnes": { "pak": "github:manybyte/libnes@=0.2.0" } }"#,
        ),
    ]);
    let error = run(
        r#"{ "pak": 1, "dependencies": {
            "@manybyte/libnes": "0.2",
            "libgfx": { "pak": "github:manybyte/libgfx@0.1" }
        } }"#,
        None,
        &mut world,
    )
    .expect_err("one build links one libnes");
    assert_eq!(
        error.to_string(),
        ".pak.json and libgfx want libnes from different sources\n\
         \x20 .pak.json → @manybyte/libnes 0.2\n\
         \x20 libgfx → github:manybyte/libnes 0.2.0"
    );
}

#[test]
fn a_dependency_wanting_a_package_from_another_source_than_use_lists_takes_the_listed_one() {
    // libgfx wants libnes 0.2.0 from GitHub; the project uses libnes from the registry.
    let world = || {
        World::new(&[
            ("@manybyte/libnes", "0.2.0", "{}"),
            ("@manybyte/libnes", "0.2.1", "{}"),
            ("github:manybyte/libnes", "0.2.0", "{}"),
            (
                "github:manybyte/libgfx",
                "0.1.0",
                r#"{ "libnes": { "pak": "github:manybyte/libnes@=0.2.0" } }"#,
            ),
        ])
    };
    let both_sources = r#"{ "pak": 1, "dependencies": {
        "@manybyte/libnes": "0.2",
        "libnes-git": { "pak": "github:manybyte/libnes@0.2" },
        "libgfx": { "pak": "github:manybyte/libgfx@0.1" }
    }, "use": ["@manybyte/libnes"] }"#;
    let one_source = r#"{ "pak": 1, "dependencies": {
        "@manybyte/libnes": "0.2",
        "libgfx": { "pak": "github:manybyte/libgfx@0.1" }
    }, "use": ["@manybyte/libnes"] }"#;
    for project in [both_sources, one_source] {
        let choice = run(project, None, &mut world()).expect("use settles libnes");
        assert_eq!(
            chosen(&choice),
            ["@manybyte/libnes 0.2.0", "@manybyte/libgfx 0.1.0"]
        );
        assert_eq!(choice.warnings.len(), 0);
    }
}

#[test]
fn a_version_pak_lock_pins_that_its_source_no_longer_lists_is_not_tried() {
    // The lock pins libnes 0.2.5 from GitHub, but its tag is gone.
    let lock = lock::parse(&format!(
        r#"{{ "lockVersion": 1, "packages": {{
            "@manybyte/libnes@0.2.5": {{ "source": "github:manybyte/libnes", "cksum": "sha256:{}", "rev": "a1b2c3" }}
        }} }}"#,
        "a".repeat(64)
    ))
    .expect("test lockfile reads");
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2" } } }"#,
        Some(&lock),
        &mut libgfx_and_sprites(),
    )
    .expect("0.2.1 is tagged");
    assert_eq!(chosen(&choice), ["@manybyte/libnes 0.2.1"]);
    assert_eq!(choice.warnings.len(), 0);
}

#[test]
fn a_yanked_version_pak_lock_does_not_pin_is_skipped() {
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@manybyte/libnes": "0.2" } }"#,
        None,
        &mut libnes().yank("@manybyte/libnes", "0.2.1"),
    )
    .expect("0.2.0 is not yanked");
    assert_eq!(chosen(&choice), ["@manybyte/libnes 0.2.0"]);
    assert_eq!(choice.warnings.len(), 0);
}

#[test]
fn a_search_that_would_run_on_gives_up_and_says_where() {
    // Eight packages each take one of seven slots, and no slot holds two: the pigeonhole,
    // which backjumping can't cut short.
    let mut packages: Vec<(String, String, String)> = Vec::new();
    for pigeon in 0..8 {
        for slot in 0..7 {
            packages.push((
                format!("@t/p{pigeon}"),
                format!("1.{slot}.0"),
                format!(r#"{{ "@t/s{slot}": "=1.{pigeon}.0" }}"#),
            ));
        }
    }
    for slot in 0..7 {
        for pigeon in 0..8 {
            packages.push((
                format!("@t/s{slot}"),
                format!("1.{pigeon}.0"),
                "{}".to_owned(),
            ));
        }
    }
    let borrowed: Vec<(&str, &str, &str)> = packages
        .iter()
        .map(|(name, number, dependencies)| (name.as_str(), number.as_str(), dependencies.as_str()))
        .collect();
    let known = World::new(&borrowed).known();
    let project = manifest(
        r#"{ "pak": 1, "dependencies": {
            "@t/p0": "1", "@t/p1": "1", "@t/p2": "1", "@t/p3": "1",
            "@t/p4": "1", "@t/p5": "1", "@t/p6": "1", "@t/p7": "1"
        } }"#,
    );
    let message = choose(&project, None, &known)
        .expect_err("no eight fit in seven slots")
        .to_string();
    assert!(
        message.starts_with(
            "pak couldn't find versions that all fit together; it stopped after 10000 tries, at @t/"
        ),
        "{message}"
    );
}

#[test]
fn packages_that_depend_on_each_other_are_each_chosen_once() {
    let mut world = World::new(&[
        ("@t/a", "1.0.0", r#"{ "@t/b": "1" }"#),
        ("@t/b", "1.0.0", r#"{ "@t/a": "1" }"#),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@t/a": "1" } }"#,
        None,
        &mut world,
    )
    .expect("a and b fit each other");
    assert_eq!(chosen(&choice), ["@t/a 1.0.0", "@t/b 1.0.0"]);
}

#[test]
fn a_version_that_requires_another_version_of_itself_gives_way_to_one_that_fits() {
    let mut world = World::new(&[
        ("@t/a", "1.0.0", r#"{ "@t/a": "=1.0.0" }"#),
        ("@t/a", "1.1.0", r#"{ "@t/a": "=1.0.0" }"#),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": { "@t/a": "1" } }"#,
        None,
        &mut world,
    )
    .expect("1.0.0 requires only itself");
    assert_eq!(chosen(&choice), ["@t/a 1.0.0"]);
    assert_eq!(choice.warnings.len(), 0);
}

#[test]
fn a_warning_from_a_candidates_own_build_names_that_build() {
    // libgfx 0.1.5 needs libnes 0.2; with libnes@0.1 in its place, the build takes libgfx 0.1.4.
    let mut world = World::new(&[
        ("@manybyte/libnes", "0.1.4", "{}"),
        ("@manybyte/libnes", "0.2.1", "{}"),
        (
            "@manybyte/libgfx",
            "0.1.4",
            r#"{ "@manybyte/libnes": "0.1" }"#,
        ),
        (
            "@manybyte/libgfx",
            "0.1.5",
            r#"{ "@manybyte/libnes": "0.2" }"#,
        ),
    ]);
    let choice = run(
        r#"{ "pak": 1, "dependencies": {
            "libnes@0.1": { "pak": "@manybyte/libnes@0.1" },
            "libnes@0.2": { "pak": "@manybyte/libnes@0.2" },
            "@manybyte/libgfx": "0.1"
        }, "use": ["libnes@0.2"] }"#,
        None,
        &mut world,
    )
    .expect("each build fits");
    assert_eq!(
        chosen(&choice),
        ["@manybyte/libgfx 0.1.5", "@manybyte/libnes 0.2.1"]
    );
    assert_eq!(
        warnings(&choice),
        [
            "in the build with libnes@0.1: using libgfx 0.1.4, not 0.1.5 (0.1.5 needs libnes 0.2; .pak.json needs 0.1)"
        ]
    );
}

mod tags {
    use crate::manifest::{GitPin, GithubRepo, PackageName};
    use crate::resolve;
    use crate::tags::{self, Refs, Tag};
    use semver::{Version, VersionReq};

    fn version(text: &str) -> Version {
        Version::parse(text).expect("valid test version")
    }

    fn repo(name: &str) -> GithubRepo {
        GithubRepo::parse(name).expect("valid test repo")
    }

    fn requirement(text: &str) -> GitPin {
        GitPin::Requirement(VersionReq::parse(text).expect("valid test requirement"))
    }

    fn refs(tags: &[(&str, &str)], branches: &[(&str, &str)], default: &str) -> Refs {
        Refs {
            default_branch: default.to_owned(),
            tags: tags
                .iter()
                .map(|(name, commit)| (name.to_string(), commit.to_string()))
                .collect(),
            branches: branches
                .iter()
                .map(|(name, commit)| (name.to_string(), commit.to_string()))
                .collect(),
            commits: std::collections::BTreeSet::new(),
        }
    }

    fn tag(name: &str, number: &str, commit: &str) -> Tag {
        Tag {
            name: name.to_owned(),
            version: version(number),
            commit: commit.to_owned(),
        }
    }

    fn prereleases() -> Refs {
        refs(
            &[
                ("v0.1.4", "1a2b3c4"),
                ("v0.2.0", "2b3c4d5"),
                ("v0.2.1", "3c4d5e6"),
                ("v0.3.0-beta.1", "6f7a8b9"),
            ],
            &[("main", "6f7a8b9")],
            "main",
        )
    }

    fn choose(repo: &GithubRepo, refs: &Refs, pin: Option<&GitPin>) -> Result<Tag, resolve::Error> {
        let tags::Choice::Versions(candidates) = tags::choose(repo, refs, pin).unwrap() else {
            panic!("expected version candidates");
        };
        let requirement = match pin {
            Some(GitPin::Requirement(requirement)) => requirement.clone(),
            None => VersionReq::STAR,
            Some(GitPin::Rev(_)) => panic!("a revision has no version to choose"),
        };
        let project = super::manifest(&format!(
            r#"{{ "pak": 1, "dependencies": {{ "candidate": {{ "pak": "github:{repo}@{requirement}" }} }} }}"#
        ));
        let origin = resolve::Origin::Github(repo.clone());
        let mut known = resolve::Known::default();
        known.add_tags(repo.clone(), &candidates);
        loop {
            match resolve::choose(&project, None, &known)? {
                resolve::Outcome::Need(needs) => {
                    for need in needs {
                        let resolve::Need::Release(requested, version) = need else {
                            panic!("the candidates already supply the versions");
                        };
                        assert_eq!(requested, origin);
                        assert!(candidates.iter().any(|tag| tag.version == version));
                        known.add_release(
                            requested,
                            version,
                            resolve::Release {
                                name: PackageName::parse(&format!(
                                    "@{}/{}",
                                    repo.owner(),
                                    repo.name()
                                ))
                                .unwrap(),
                                dependencies: Vec::new(),
                                has_overrides: false,
                            },
                        );
                    }
                }
                resolve::Outcome::Chosen(choice) => {
                    return Ok(candidates
                        .into_iter()
                        .find(|tag| tag.version == choice.packages[&origin].version)
                        .unwrap());
                }
            }
        }
    }

    #[test]
    fn a_requirement_picks_the_newest_matching_semantic_version() {
        let refs = refs(
            &[
                ("v1.9.0", "1a2b3c4"),
                ("1.10.0", "2b3c4d5"),
                ("v2.0.0", "3c4d5e6"),
                ("release-3", "4d5e6f7"),
            ],
            &[],
            "main",
        );
        assert_eq!(
            choose(&repo("manybyte/libnes"), &refs, Some(&requirement("1.2"))).unwrap(),
            tag("1.10.0", "1.10.0", "2b3c4d5")
        );
    }

    #[test]
    fn an_exact_requirement_keeps_its_version() {
        let refs = refs(&[("1.2.0", "1a2b3c4"), ("v1.2.1", "2b3c4d5")], &[], "main");
        assert_eq!(
            choose(
                &repo("manybyte/libnes"),
                &refs,
                Some(&requirement("=1.2.0"))
            )
            .unwrap(),
            tag("1.2.0", "1.2.0", "1a2b3c4")
        );
    }

    #[test]
    fn combined_comparators_use_the_existing_semver_matching() {
        let refs = refs(
            &[
                ("1.2.0", "1a2b3c4"),
                ("1.4.0", "2b3c4d5"),
                ("1.5.0", "3c4d5e6"),
            ],
            &[],
            "main",
        );
        assert_eq!(
            choose(
                &repo("manybyte/libnes"),
                &refs,
                Some(&requirement(">=1.2, <1.5"))
            )
            .unwrap(),
            tag("1.4.0", "1.4.0", "2b3c4d5")
        );
    }

    #[test]
    fn a_version_requirement_on_an_untagged_repo_names_the_problem() {
        let refs = refs(&[("release-3", "5e6f7a8")], &[("main", "5e6f7a8")], "main");
        let error =
            choose(&repo("manybyte/famistudio"), &refs, Some(&requirement("4"))).unwrap_err();
        assert_eq!(
            error.to_string(),
            "github:manybyte/famistudio has no versions yet"
        );
    }

    #[test]
    fn the_prerelease_story_names_the_unmatched_requirement_and_beta() {
        let error = choose(
            &repo("manybyte/libnes"),
            &prereleases(),
            Some(&requirement("0.3")),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "libnes 0.3 is only out as a test version, 0.3.0-beta.1"
        );
        assert_eq!(
            error.problems(),
            &[resolve::Problem::NoMatch {
                origin: resolve::Origin::Github(repo("manybyte/libnes")),
                chain: resolve::Chain {
                    packages: vec![],
                    requirement: VersionReq::parse("0.3").unwrap()
                },
                versions: vec![
                    version("0.1.4"),
                    version("0.2.0"),
                    version("0.2.1"),
                    version("0.3.0-beta.1")
                ],
                prerelease: Some(version("0.3.0-beta.1")),
            }]
        );
    }

    #[test]
    fn an_explicit_prerelease_requirement_selects_the_beta() {
        assert_eq!(
            choose(
                &repo("manybyte/libnes"),
                &prereleases(),
                Some(&requirement("0.3.0-beta.1"))
            )
            .unwrap(),
            tag("v0.3.0-beta.1", "0.3.0-beta.1", "6f7a8b9")
        );
    }

    #[test]
    fn no_requirement_selects_the_newest_release_and_skips_the_beta() {
        assert_eq!(
            choose(&repo("manybyte/libnes"), &prereleases(), None).unwrap(),
            tag("v0.2.1", "0.2.1", "3c4d5e6")
        );
    }

    #[test]
    fn prerelease_opt_in_does_not_admit_a_different_version_core() {
        let refs = refs(
            &[("v0.3.0-beta.1", "1a2b3c4"), ("v0.3.1-beta.1", "2b3c4d5")],
            &[],
            "main",
        );
        assert_eq!(
            choose(
                &repo("manybyte/libnes"),
                &refs,
                Some(&requirement(">=0.3.0-beta.1, <0.4"))
            )
            .unwrap(),
            tag("v0.3.0-beta.1", "0.3.0-beta.1", "1a2b3c4")
        );
    }

    #[test]
    fn only_prerelease_tags_do_not_trigger_default_branch_fallback() {
        let refs = refs(
            &[("v0.3.0-beta.1", "6f7a8b9")],
            &[("main", "6f7a8b9")],
            "main",
        );
        let error = choose(&repo("manybyte/libnes"), &refs, None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "libnes * is only out as a test version, 0.3.0-beta.1"
        );
    }

    #[test]
    fn duplicate_version_spellings_choose_deterministically() {
        let refs = refs(&[("v1.2.0", "2b3c4d5"), ("1.2.0", "1a2b3c4")], &[], "main");
        assert_eq!(
            choose(&repo("manybyte/libnes"), &refs, None).unwrap(),
            tag("1.2.0", "1.2.0", "1a2b3c4")
        );
    }
}

#[test]
fn an_unpinned_github_dependency_uses_only_its_fixed_origin() {
    let mut world = World::new(&[("github:acme/lib", "1.0.0", "{}")]);
    let project = manifest(
        r#"{"pak":1,"dependencies":{
            "tagged":{"pak":"github:acme/lib@1"},
            "unpinned":{"pak":"github:acme/lib"}
        },"use":["tagged"]}"#,
    );
    let mut known = world.known();
    let Outcome::Chosen(choice) = choose(&project, None, &known).unwrap() else {
        panic!("the tagged release is known");
    };
    assert_eq!(keys(&choice), ["tagged github:acme/lib 1.0.0"]);

    let unpinned = &project.dependencies[1].source;
    known.add_fixed(
        unpinned,
        version("2.0.0"),
        Release {
            name: PackageName::parse("@acme/lib").unwrap(),
            dependencies: Vec::new(),
            has_overrides: false,
        },
    );
    let Outcome::Chosen(choice) = choose(&project, None, &known).unwrap() else {
        panic!("both releases are known");
    };
    assert_eq!(
        choice.keys["unpinned"],
        (
            Origin::Fixed("github:acme/lib".to_owned()),
            version("2.0.0")
        )
    );
}

#[test]
fn an_override_keeps_candidates_aliases_and_checks_their_written_requirements() {
    let mut world = World::new(&[
        ("github:acme/fix", "2.0.0", "{}"),
        ("@acme/fix", "1.0.0", "{}"),
    ]);
    let project = manifest(
        r#"{"pak":1,"dependencies":{"a":{"pak":"@acme/fix@1"},"b":{"pak":"@acme/fix@2"}},
            "overrides":{"@acme/fix":{"pak":"github:acme/fix@2"}}}"#,
    );
    let known = world.known();
    let error = choose(&project, None, &known).expect_err("one alias requires version 1");
    assert!(
        matches!(error.problems(), [Problem::Conflict { package, .. }]
        if package.to_string() == "@acme/fix")
    );

    let mut project = project;
    let Outcome::Chosen(choice) =
        super::choose_allowing_conflicts(&mut project, None, &known).unwrap()
    else {
        panic!("all releases are known");
    };
    assert_eq!(chosen(&choice), ["@acme/fix 2.0.0"]);
    assert_eq!(
        keys(&choice),
        ["a github:acme/fix 2.0.0", "b github:acme/fix 2.0.0"]
    );
    assert_eq!(choice.beside.len(), 0);
    assert_eq!(
        project.allow_conflicts,
        [PackageName::parse("@acme/fix").unwrap()]
    );
}
