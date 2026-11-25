# pak Format Spec, rev 3

Oct 23, 2026

This revision merges three sources into one document:

1. The pak Format Spec of Oct 17, 2026 (rev 2).
2. `rpm-answers.md`, Shawn's answers to the rev 2 open questions and issue #1.
3. The Oct 23 decisions on multiple versions, aliases, include roots, library formats and the rename to `pak`.

Where they disagree, later sources win: 3 over 2, 2 over 1. The revision history at the end lists what changed from rev 2.

This spec covers pak only. How a particular client integrates pak, such as Studio, is that client's own document.

All examples in this spec are illustrative. Package names, versions, boards, toolchains and file lists in them are not requirements.

## Purpose and scope

A pak says what it is, what it depends on, which files it contains and how they are laid out when installed. The format serves every client equally: a desktop CLI, an editor, a browser-based tool or anything later.

Version 1 is exercised with NES paks built with ca65 and cc65, but nothing in the format assumes a CPU, console or toolchain.

**Why not npm.** Identity, semver, lockfiles and overrides follow established practice. A separate format is justified by the environment:

- **Link-level resolution.** A project may install several versions of a package, but one build links only one, since duplicate symbols fail to link and duplicate code costs ROM.
- **Browser-native operation.** pak has to run inside a browser's virtual file system, with storage quotas and no native binaries, as well as natively from a CLI.
- **A native, multi-language consumer.** Paks hold headers, assembler includes, libraries, linker configs, tile data, samples and songs, consumed by a toolchain rather than loaded by a runtime.
- **Assets as first-class packages,** with the licensing questions that brings.
- **Templates as plain folders,** rather than project creation by running package code.

## Design principles

1. **Delivery, not build semantics.** pak never reads the contents of a file. It classifies files by kind from their extension and folder, and selects which files a build receives, but what a file means is the toolchain's business.
2. **Tags describe, they don't bind.** Platform, CPU, toolchain and kind are tags for search and filtering. pak never interprets them.
3. **The project owns its build.** Installing never edits build or linker configuration.
4. **The consumer controls what runs and what gets written.** pak executes no package code on the consumer's machine, and packages unpack only into `.paks/`.
5. **Standard folders earn defaults.** pak knows the common file kinds and folders. A package that follows them needs no file list. A package that doesn't still packs, publishes and installs normally by listing its files.
6. **Platform neutral.** A new platform never needs a format change.
7. **Versions are immutable.** A published version never changes. Mistakes are yanked, not overwritten. The one exception is a copyright takedown (see Governance).
8. **No git required to publish.** A pak is built from project contents.

Declared resource claims (zero page, RAM, segments, vectors) are deliberately absent. The linker determines them authoritatively from what is actually linked. With dead-code elimination, declared totals would only be upper bounds, and zero page use for compiled code isn't known until link time. Tools can surface conflicts before a build by analyzing installed files directly.

## Names and files

| Name | What it is |
| --- | --- |
| `pak` | The CLI |
| `.pak` | A published archive. A zip with `.pak.json` at its root. A git package commits it at its repo root as `<name>.pak` |
| `.pak.json` | The manifest, at the project root. UTF-8 JSON |
| `pak.lock` | The lockfile, committed with the project |
| `.paks/` | Installed paks, per project, not in version control |

"Pak" is a nod to the Game Paks of the 1980s. Every path in a manifest is relative and uses forward slashes. Paths in `files`, `profiles` and `main` may not contain `..`. `.` or `./` names the project root, and a leading `./` is dropped; past that, a path may not have a `.` or empty segment, as in `a/./b` or `a//b`. Dependency and override paths may, since they point at other projects.

## Manifest fields

Identity fields are required only to publish. A project that only consumes paks carries a manifest with `pak` and `dependencies`.

`schema/pak.schema.json` is the JSON Schema for `.pak.json` version 1, which changes only by new optional fields.

| Field | Type | Required to publish | Purpose |
| --- | --- | --- | --- |
| `pak` | integer | Always | Format version, `1`. Clients reject versions they don't know |
| `name` | string | Yes | `@owner/name`. Lowercase `a-z`, `0-9`, `-`, at most 64 characters per part, no leading, trailing or doubled `-`, and no part Windows keeps for a device, such as `con`, `nul` or `com1`, since each part becomes a folder under `.paks/` |
| `version` | string | Yes | Semantic Versioning 2.0 |
| `description` | string | Yes | One line, at most 200 characters |
| `license` | string | Yes | SPDX expression |
| `tags` | string\[\] | No | Search and filtering |
| `main` | string or object | No | Entry point, for tools that want one |
| `files` | array | No | Files every build gets. Also the packing list. Defaults to the standard folders |
| `profiles` | object | No | Named builds of the package, each listing the files it adds |
| `kinds` | object | No | File endings for each kind, for endings pak doesn't know |
| `exclude` | string\[\] | No | Globs trimmed from `files` and `profiles` |
| `compatibility` | array | No | What the pak works with (packages), or what the project is (games) |
| `dependencies` | object | No | Packages this one needs |
| `peerDependencies` | object | No | Shared packages the consuming project must provide |
| `use` | string\[\] | No | The dependencies the project chooses to use where more than one copy of a package conflicts |
| `glossary` | object | No | The project's terms and the other names that mean the same. Rejected at publish |
| `allowConflicts` | string\[\] | No | Packages whose version conflicts the project accepts |
| `overrides` | object | No | Consumer-side replacements. Rejected at publish |
| `scripts` | object | No | `prepack` only in v1 |
| `authors`, `repository`, `homepage`, `readme` | various | No | Display metadata |

For semver purposes, a pak's public API includes everything in its headers and include files. Changing a macro in an `.inc` changes the code it expands into in every consumer.

**Unknown fields** produce a warning when a manifest is read and are rejected at publish. This catches typos where they matter without breaking older clients when the format gains fields. Breaking changes are gated by the `pak` version. A client reads every format version it ever accepted, so a new version never strands a file written for an older one.

**License** must be an SPDX expression built from ids on the SPDX license list, or `LicenseRef-` for a custom license. Clients bundle the list. Locally, any well-formed expression is accepted. At publish, unknown ids such as `TODO` are rejected.

## Tags and main

**Tags** are free-form lowercase strings that pak indexes but never acts on. A conventional vocabulary keeps filtering useful:

| Group | Examples |
| --- | --- |
| Kind | `lib`, `engine`, `source`, `template`, `assets`, `tool`, `game` |
| Toolchain | `retro65`, `ca65`, `cc65`, `wla-dx` |
| Platform | `nes`, `snes`, `c64`, `apple2`, `neogeo` |
| CPU | `6502`, `65816`, `spc700`, `z80`, `m68000` |
| Hardware | `nrom`, `unrom`, `mmc1`, `mmc3`, `axrom`, `m30`, `lorom` |
| Content | `audio`, `dmc`, `tracker`, `chr`, `palette` |

**`main`** names the pak's entry point for tools that want one, such as an editor opening a library's primary header. It may name a file or a directory. A map covers more than one entry point; its keys are free-form names the author chooses, and pak doesn't interpret them:

```json
"main": "include/engine.h"
"main": { "c": "include/snd.h", "asm": "include/snd.inc", "pascal": "units/snd.pas" }
```

Build tools don't use `main`. They ask `pak path` by kind (see Build integration).

## Files, kinds and profiles

### Kinds

pak classifies files by extension:

| Kind | Extensions |
| --- | --- |
| `lib` | `.lib`, `.a` |
| `cfg` | `.cfg` |
| `dbg` | `.dbg` |
| `include` | `.h`, `.inc` |

These are the predefined kinds. They are conveniences for common cases, not a list of supported languages or toolchains. pak can't know every file type, so a package adds `kinds` for any ending pak doesn't know:

```json
"kinds": {
  "lib": [".ilib"],
  "obj": [".oo"],
  "include": [".pas", ".bas"],
  "tutorial": [".md", ".txt"]
}
```

- Kind names are free-form. A package may use the predefined kinds or name its own, and `pak path --kind` accepts any name. Packages should prefer the predefined names, so tools find their files.
- An extension may appear under only one kind. `pak it` fails if it appears twice.
- A package's `kinds` apply only to its own files, never to other packages'.
- pak doesn't enforce kind names. A project maps other packages' names to its own with `glossary`.

### Standard folders

pak knows these folders: `include/` and `inc/` hold headers, plus `lib/`, `src/`, `assets/`, `docs/`, `README.md` and `LICENSE`. `build/` and `temp/` are scratch and are never packed by default. Like the built-in kinds, these are conveniences. A package using other folders declares them in `files`, for example `{ "path": "units/", "kind": "include" }`.

This is the standard layout, and `pak init` writes it into `files` so every project starts with it in plain view:

```json
"files": ["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"]
```

A project grows into the standard folders, so one listed in `files` that the project doesn't have yet is skipped: `pak it` packs the rest. `README.md`, `LICENSE` and every other listed file must exist. The author edits the list like any other, renaming a folder or adding one.

A package with no `files` packs the standard folders it has.

### Files

`files` lists what every build of the package gets. It is also the packing list: nothing enters the archive unless `files` or a profile names it.

- A file or folder keeps its project path in the package.
- An optional `to` gives it a tidier place when the author's build output is untidy. Files aimed at the same place fail `pak it`, naming each.
- A header folder with a non-standard name declares its kind.

```json
"files": [
  "inc",
  "include",
  { "path": "headers/", "kind": "include" },
  { "path": "build/out/fx.lib", "to": "lib/fx.lib" },
  "README.md",
  "LICENSE"
],
"exclude": ["include/**/*.bak"]
```

`exclude` trims within listed entries. Its globs match project paths. A pattern without `/` matches the base name anywhere, as in `.gitignore`.

The packer always excludes `.git/`, `.paks/`, `.projrc` and credential files, even if listed. It does not exclude build output, since libraries are build products. Symbolic links are never packed or followed.

`pak it` prints the number of files packed and the archive's size and checksum. It reports what went in, never what was left out. `pak it --list` also prints every file packed, so authors can see exactly what consumers receive.

### Profiles

A profile is one build of a package, named by its author: a board for libnes, a console for a multi-platform library. Each profile lists only the files its build adds on top of `files`.

```json
"profiles": {
  "nrom":  ["build/lib/libnes-nrom.lib",  "cfg/libnes-nrom.cfg"],
  "unrom": ["build/lib/libnes-unrom.lib", "cfg/libnes-unrom.cfg"],
  "mmc1":  ["build/lib/libnes-mmc1.lib"]
}
```

- A profile never inherits from another profile and never removes a file.
- A combination, such as a separate PAL build, is written as its own profile: `"unrom-pal": [...]`.
- A package with profiles has no default. The consuming project must pick one (see Dependencies).
- Choices made in code stay in code. libnes ships every region in each board's library, and the project picks one with `NES_REGION = SYS_PAL` before including `nes/sys.inc`. FamiStudio ships as source and the project configures it in its own code.
- `pak it` fails if any file a profile lists is missing.

A file can have alternatives, such as the same library built for two toolchains. A sub-list holds them in the author's order of preference (see Alternatives).

## Dependencies

### Requirements

Dependencies map a name to a version requirement. The operators `^`, `~`, `=`, `>`, `>=`, `<` and `<=` are supported, and commas combine them.

Requirements follow Cargo:

- A bare version means caret. `0.1.0` and `0.1` both accept `>=0.1.0, <0.2.0`, and `1.2` accepts `>=1.2.0, <2.0.0`.
- An exact version is written with `=`: `=0.2.0` accepts only 0.2.0.
- A prerelease matches only a requirement that names a prerelease with the same `major.minor.patch`.

### Version selection

A first install takes the newest unyanked version that satisfies the requirement. The lockfile then pins it, so a project keeps its versions until the user moves them with `pak update`.

If a pick causes a conflict later in the graph, pak goes back and tries older versions until everything fits. When it settles on an older version than the newest, it says so:

```
warning: using libgfx 0.1.4, not 0.1.5 (0.1.5 needs libnes 0.3; sprites needs 0.2)
```

Only when no combination fits does the install stop with a conflict.

**Libraries record exact versions.** A library is a fixed build: its `.lib` has the macros, constants and sizes from its dependencies' headers built in. So `pak install <pkg>` writes an exact requirement (`=1.2.0`) in any project with a `name` and `version`, the fields that make it publishable, and a caret range (`1.2`) in a project without them, such as one that is never published. A version typed in the command, such as `pak install @retro65/audio-pak@1.2`, is written as typed. pak never swaps in a different version on its own.

### Conflicts

When packages require different versions of the same package, the install stops and shows each chain:

```
error: libgfx and sprites want different libnes
  libgfx → @shawn/libnes 0.2.0
  sprites → @shawn/libnes 0.2.1
resolve: one build links one libnes; if one version works for both, install again with --allow-version-conflict
```

Allowing a conflict is a project setting. `pak install --allow-version-conflict` installs the project's chosen version and records the decision in `.pak.json`:

```json
"allowConflicts": ["@shawn/libnes"]
```

Anyone with the project then installs without the flag. Every install still warns: `libgfx was built for @shawn/libnes 0.2.0, using 0.2.1`. pak does not judge whether the forced version is safe; the user tests the build. `pak check` keeps reporting the conflict as a warning.

**Parked: a linker check.** A toolchain whose object files record the values they took from another package's headers can compare them against the version actually linked and report a mismatch. That is the toolchain's job; pak never reads source or object files.

### Dependency entries

A dependency is a string or an object, following Cargo. This example is illustrative; it shows each form side by side:

```json
"dependencies": {
  "@shawn/libgfx": "0.1.0",

  "libnes@0.1": { "pak": "@shawn/libnes@0.1", "profile": "unrom" },
  "libnes@0.2": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },

  "libnes-git": { "pak": "github:manybyte/libnes#a1b2c3", "profile": "unrom" },

  "@shawn/engine": {
    "version": "0.1",
    "path": "../engine",
    "git": "https://github.com/shawn/engine",
    "rev": "v0.1.0"
  }
},
"use": ["libnes@0.2"]
```

- **String:** the key is the package name and the value is the version requirement.
- **`"pak"`:** which package, as a registry name with a requirement, a `github:` source, or a `file:` path to a `.pak` file on this machine. With `"pak"`, the key is a name the project chooses, the alias.
- **`"profile"`:** which profile of the package the project's builds use.
- **`"path"`:** a project on disk. `version`, `git` and `rev` apply only here.

The top-level `"pak": 1` is the manifest's format version. Inside a dependency, `"pak"` names a package. They sit at different levels and never clash.

### Multiple candidates and aliases

Two situations produce more than one candidate for the same package:

1. More than one version of a package, such as libnes 0.1 and 0.2.
2. Packages with the same name from different sources, such as two owners' `libnes`, or libnes from the registry and from git.

Both are resolved the same way. Each candidate is installed under its own alias, and a build links only one of them.

```json
"dependencies": {
  "libnes@0.1": { "pak": "@shawn/libnes@0.1", "profile": "unrom" },
  "libnes@0.2": { "pak": "@shawn/libnes@0.2", "profile": "unrom" }
},
"use": ["libnes@0.2"]
```

- Candidates with the same package name flatten to the same paths, which is a conflict.
- `"use"` lists the dependencies the project chooses to use, by their property names in `dependencies`. Switching is one edit to `"use"` followed by a rebuild, whose `pak install` moves the link (see Make and scripts).
- A candidate `"use"` doesn't pick installs like any dependency, its own dependencies included, each chosen as if `"use"` picked it. If they can't be chosen, the install fails, though no build links that candidate yet: a version conflict among them is accepted only through `allowConflicts`, as any other is (see Conflicts). A warning from choosing them that the build itself doesn't give names their build: `warning: in the build with libnes@0.1: using libgfx 0.1.4, not 0.1.5 (0.1.5 needs libnes 0.2; .pak.json needs 0.1)`.
- If `"use"` lists none of the conflicting candidates, pak fails. It never guesses.
- A package installed under one name has no conflict and needs no `"use"` entry.
- More than one version of a package in one link is an error. `pak install` never links two, but a `.paks/` changed by hand can: when a package's link and a later header root reach two versions, `pak check` reports it:

```
$ pak check
error: @shawn/libnes linked twice
    .paks/@shawn/libnes@0.1.4  (libnes@0.1)
    .paks/@shawn/libnes@0.2.0  (libnes@0.2)
resolve: list one of them in "use"
```

### Picking a profile

The project picks one profile per package that has profiles:

```json
"dependencies": {
  "@shawn/libnes": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },
  "@shawn/libgfx": "0.1.0",
  "@shawn/famistudio2": "4.4.1"
}
```

- `pak install @shawn/libnes --profile unrom` writes the pick.
- If the project names no profile, the install fails and lists the choices: `libnes needs a profile: nrom, unrom, mmc1, mmc3, axrom, m30`. `pak install <pkg>` without `--profile`, run in a terminal, lists the same choices and asks for one.
- A library that depends on libnes, such as libgfx, picks none. The project's pick applies.

### Path dependencies

A path dependency points at another project on disk. `pak install` copies the files its `files` and the picked profile name into `.paks/`, like any package, and copies them again when they change. An optional git address and pinned revision let pak clone it when the path is missing:

```json
"@shawn/engine": {
  "version": "0.1",
  "path": "../engine",
  "git": "https://github.com/shawn/engine",
  "rev": "v0.1.0"
}
```

- The lockfile records the revision actually cloned, so every machine gets the same code.
- At publish, `path`, `git` and `rev` are dropped and `version` is published. Publishing fails without a `version`, or if that version isn't in the registry.

### Git installs

A repo's tags are its versions: `v1.2.0` and `1.2.0` both mean 1.2.0. `pak install github:manybyte/libnes@1.2` writes `"libnes": { "pak": "github:manybyte/libnes@1.2" }`, a requirement like any other, and installs the newest tag it accepts. `pak update` and `pak outdated` read the repo's tags. `#<rev>` pins a tag, branch or commit instead: `pak install github:manybyte/libnes#a1b2c3`.

- A tag whose `.pak.json` gives a different version stops the install and names both: `libnes tag v1.2.0 holds version 1.3.0`.
- Tags that aren't versions, such as `release-3`, are ignored for version requirements but can still be pinned with `#`.
- **A repo with no version tags** falls back to its default branch: `pak install github:manybyte/libnes` writes `"pak": "github:manybyte/libnes#main"`, and `pak.lock` records the commit. `pak update` moves it to that branch's newest commit. A version requirement on such a repo fails and says the repo has no version tags.
- The repo commits its packed archive at the root as `<name>.pak`, where `<name>` is the package name without its scope: `libnes.pak` for `@manybyte/libnes`. pak reads `.pak.json` at that commit for the name, then downloads that one file, so no git is needed on the machine and the same install works in a browser. A repo with no `<name>.pak` at that commit stops the install and names the file.
- A tag or branch is turned into its commit, and `pak.lock` records it.
- It unpacks like any package, under the name its `.pak.json` gives: `.paks/@manybyte/libnes@1.2.0/` for a version from a tag, `.paks/@manybyte/libnes@a1b2c3/` for a `#` pin.
- Nothing runs on the user's machine at install.
- Git dependencies are allowed locally and rejected at publish.

### Local packages

A package can also come from this machine: a `.pak` file someone built with `pak it`, or the package's project folder. `pak install <pkg>` reads an argument that starts with `./` or `../` as one of these.

- **A `.pak` file** installs into `.paks/` like a download. `pak install ../libnes/libnes.pak --profile unrom` writes `"libnes": { "pak": "file:../libnes/libnes.pak", "profile": "unrom" }`, and `pak.lock` records the file's checksum.
- A rebuilt file is picked up by the next `pak install`: `updated @manybyte/libnes 0.2.1: ../libnes/libnes.pak changed`. `pak install --locked` fails instead, since `pak.lock` no longer matches.
- **A folder** is a path dependency (see Path dependencies). `pak install ../libnes --profile unrom` writes `"@manybyte/libnes": { "path": "../libnes", "profile": "unrom" }` and copies the package's files into `.paks/`. A rebuilt library is picked up by the next `pak install`: `updated @manybyte/libnes 0.2.1: ../libnes changed`.
- A folder without a `.pak.json`, or a file that doesn't exist, stops the add and names it.
- `pak it` refuses a package that depends on a `.pak` file, since nobody else has that file, and names the dependency. `pak it --allow-local` packs it anyway, for a team whose members all have the file.

### Peer dependencies

A pak that must share one instance with the project, such as a sound driver that owns hardware, is declared as a peer dependency by the paks that use it.

- Only the project's own `dependencies` satisfy a peer. A copy pulled in by another package doesn't count, since the point of a peer is that the project chooses which version owns the hardware.
- If the project has more than one copy of the peer under aliases, the copy `"use"` lists is the one that counts.
- pak never installs a peer on its own. A missing peer fails the install, and `pak install <pkg>` offers to add it.
- A peer whose version doesn't fit fails the install. `--allow-version-conflict` lets it through for that package, recorded in `allowConflicts`, the same as any other conflict.

```json
"peerDependencies": { "@shawn/libsnd": "0.2" }
```

### Overrides

Deliberate local changes to a dependency are explicit and survive reinstalls. An override replaces the package throughout the project's graph, is recorded in the lockfile, and is rejected at publish.

```json
"overrides": { "@acme/sfx-pack": { "path": "patches/sfx-pack" } }
```

- The key is the package name. The value is any dependency form: a requirement, a `pak` source (registry, `github:` or `file:`) or a `path`. The replacement installs into `.paks/` like any package.
- The replacement's `.pak.json` gives the same package name. A different name stops the install: `patches/sfx-pack holds @shawn/sfx-pack, not @acme/sfx-pack`.
- Every dependency on the package, at any depth and under any alias, gets the replacement. An override is not a `"use"` pick.
- A replacement whose version doesn't meet a requirement on the package is a version conflict: the install stops, and `allowConflicts` accepts it (see Conflicts).
- Overriding a package that nothing depends on stops the install: `nothing depends on @acme/sfx-pack`.
- An override names no `profile`. The project's pick in `dependencies` applies to the replacement. Its own dependencies install like any package's.
- Candidates an override makes the same package need no `"use"` pick.
- Only the project's own overrides apply. A dependency's `overrides` are ignored, with a warning: `ignored overrides in @shawn/engine: only the project's own apply`.

## Installing

### Location and layout

Each project has its own `.paks/` folder. A package unpacks into `.paks/@owner/<name>@<version>/`, each file at its path in the package:

```
.paks/@shawn/libnes@0.2.0/inc/nes/sys.inc
```

The owner is part of the folder name, as it is part of the package name, so packages from different owners never share a folder. A git install pinned with `#` is named by its revision, `.paks/@manybyte/libnes@a1b2c3/`.

Beside its versions, a package has one link with no version, `.paks/@owner/<name>`, to the header folder of the version the build uses:

```
.paks/@shawn/libnes → libnes@0.2.0/inc
```

- `pak install` points the link at the candidate `"use"` picks, or the only one, and puts back a link that zipping or moving the project broke. A candidate the build doesn't use has no link.
- The link is a relative symbolic link, and a directory junction on Windows.
- The header folder is the first one in the package's `files` that it has: `include/`, `inc/` or a folder declared with kind `include`. A package with no header folder has no link.
- `.paks/` holds the versioned package folders, their version-free links, and the `.short` include view.
- Builds use `pak path` to find headers, libraries, configs and assets. For headers, it prints `.paks/.short` and `.paks` in that order.

Packages with the same name from different sources are candidates for one package, resolved with aliases and `"use"` (see Dependencies).

Upgrading replaces the previous version's folder, unless the project installs both under aliases.

Because the version is in the path, every upgrade moves the files. Nothing should hardcode these paths: include lines use the short or owner form, and build files ask `pak path`.

### Version control

`.paks/` is kept out of version control and rebuilt from the lockfile. `pak init` adds it to `.gitignore`.

Clients keep downloaded archives in a local cache keyed by checksum, so an install needs the network only for a version the machine has never fetched. This relies on the registry never deleting a published archive, apart from takedowns. A project zipped for backup should include `.paks/` so it builds offline when restored.

### Installed files

A package's checksum in `pak.lock` covers its files, not the archive's bytes: the SHA-256 of each file, listed with its path in path order, hashed together. Each file gives one line, `<sha256 in lowercase hex>  <path>` and a newline, the format `sha256sum` prints; the lines are in byte order of their paths, and the checksum is `sha256:` and the lowercase hex SHA-256 of all the lines. pak computes it from the archive before writing anything, so it stays the same when the project switches profile.

- Installed files are read-only, so an editor doesn't save over them by accident. The folders that hold them stay writable, so deleting a package's folder works as for any folder.
- `pak.lock` also records `installed`, the checksum of the files copied into the package's folder, when it differs from `cksum`.
- `pak verify` hashes each package's folder the same way and names every package whose files no longer match `pak.lock`. Nothing else checks installed files.
- Deleting a package's folder and running `pak install` puts the original back.
- A package meant to be changed is changed through an override (see Overrides), never inside `.paks/`.

### Install safety

An install never asks a question. Each problem has a fixed outcome.

A package writes only inside its own install folder. The following stop the install, and publishing rejects such packages in the first place:

| Threat | Prevented |
| --- | --- |
| Escaping the folder | Archive entries with `..`, absolute paths, drive letters or symbolic links |
| Version control internals | Files aimed at `.git/`, such as a hook script that runs on the next commit |
| Case collisions | Paths differing only by case, which are one file on macOS or Windows, or by how an accented letter is written (`é` as one character or as `e` and an accent), which are one file on macOS |
| Windows device names | Paths with a part Windows keeps for a device, alone or before an extension, such as `CON`, `nul.h` or `com1/`, which can't be created on Windows |
| Resource exhaustion | Archives over the install limits |

Case collisions and Windows device names are the only ones that can be let through. A project that already uses such names, on a system where they work, keeps them: `pak it --allow-fsnames` packs them and `pak install --allow-fsnames` installs them, each printed as a warning. Where the system reads two files as one, the file installed last replaces the other; where it reads a file and a folder as one, the install stops at the second. Nothing lets the other threats through.

The 7-Zip listing is checked before extraction, and the extracted file set must match it exactly. Only zip is accepted.

Dotfiles are allowed inside `.paks/`, since a source pak ships its build file.

### Install limits

| Limit | Default |
| --- | --- |
| Per package | 64 MB |
| Per file | 64 MB |
| Unpacked in total | 256 MB |
| Entries | 10,000 |

`--max-size` raises these install limits for one install, for example for an asset pack the size of a full Neo Geo game. It is separate from the registry's publish limit, `maxsize`. The same defaults hold in every client. Git installs meet only the install limits, since they never pass through publish. The install limits stay above the registry's publish limit.

## Build integration

The format defines no build system integration. Instead, `pak path` reads the lockfile and prints locations for the current project, so any build system can find installed files, the way pkg-config serves C builds.

```
pak path --kind <kind>             every package the project's builds link
pak path <pkg> --kind <kind>       one package
pak path <pkg>                     one package's installed folder
```

The folder form serves files with no build kind, such as an asset pack's samples and songs.

Kinds are those in Files, kinds and profiles: `include`, `lib`, `cfg`, `dbg` and any a package declares. Output is one path per line, for the dependencies `"use"` lists and the profiles the project picked. Only one version of each package is ever emitted.

**Order.** Linkers such as ld65 read libraries left to right, so `pak path` prints each package before the packages it depends on. Packages that don't depend on each other follow `.pak.json` order, and a dependency cycle is an error. Within a package, its `files` come before its profile files.

A project that wants a different order builds it in its own build file, asking `pak path <pkg>` per package.

### Include roots

An include can use either of these forms:

- **Short form** from any header folder, as in `.include "nes/sys.inc"`.
- **Owner form** through the package's version-free link, as in `.include "@manybyte/libnes/nes/sys.inc"`.

`pak path --kind include` prints the short view first and the root for owner includes second.

```
$ pak path --kind include
.paks/.short
.paks
```

Every install replaces the whole short view. For the packages the build links, the view uses each file's path relative to its header folder. A path with one match is a link. The link goes through the package's version-free link for the first header folder and through its versioned package folder for later header folders.

The owner form reaches the first header folder. Use the versioned path from `.paks` for a file in a later header folder, such as `@manybyte/libnes@0.2.1/include/nes/sys.h`.

**Conflicts.** pak compares short paths using the same name folding as on case-insensitive file systems. When two packages or two header folders of one package answer a short path, the view has a stub there. `pak install` and `pak check` both warn and succeed, and `pak path` still prints both roots. The stub stops only a build that includes that path. Widen the include to the owner form or the versioned path for the file the build needs.

```
$ pak install
installed @acme/nesutil 1.0.0
installed @manybyte/libnes 0.2.1, profile unrom
warning: two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead
```

The stub has one error line for ca65, RGBDS and C.

```text
.error "two packages have nes/sys.inc: replace your include with .include '@manybyte/libnes/nes/sys.inc' or .include '@acme/nesutil/nes/sys.inc'"
FAIL "two packages have nes/sys.inc: replace your include with INCLUDE \"@manybyte/libnes/nes/sys.inc\" or INCLUDE \"@acme/nesutil/nes/sys.inc\""
#error two packages have nes/sys.inc: replace your include with #include "@manybyte/libnes/nes/sys.inc" or #include "@acme/nesutil/nes/sys.inc"
```

Use double quotes in the actual ca65 `.include` line. The stub's ca65 message uses single quotes inside its string so it works with default assembler settings.

Candidates with the same package name require a `"use"` pick. The selected candidate contributes its headers to the view. Installation fails if none is listed.

When a short header path is also a folder in the view, pak keeps the folder and omits the file's entry. Both commands warn `nes is a folder in another package: write @acme/nesx/nes`, or `nes is also a folder: write …` when the folder is only in another root of the same package.

### Alternatives

A sub-list in `files` or a profile holds alternatives for one file, in the author's order of preference. Each alternative may say which compatibility entry it is for:

```json
"unrom": [
  [
    { "path": "build/lib/libnes-unrom.ilib", "for": "retro65" },
    { "path": "build/lib/libnes-unrom.lib" }
  ],
  "cfg/libnes-unrom.cfg"
]
```

```
for each sub-list in the package's files and the selected profile:
    use the first alternative whose "for" matches the project's compatibility
    an alternative with no "for" matches any project
    no alternative matches → nothing from this sub-list; pak check warns
entries outside sub-lists are always used
```

- `"for"` matches the same way as a compatibility entry: by exact name, plus an optional minimum version.
- A project with no `compatibility` matches no `"for"`. It gets the alternative with no `"for"`, if there is one.
- An author can be explicit, with `"for"` on every alternative, or brief, with a last alternative that has none.
- pak knows no file formats and ranks nothing. The author's order decides.
- Order within a package follows its list.

### Make and scripts

These are the canonical build files: a Makefile, a shell script and a Windows batch file. Each names no path into `.paks/` and no version; every location comes from `pak path`. Tools are called by name, so they come from `PATH`, and the Makefile lets a project point at another toolchain with `make CA65=… LD65=…`. A toolchain's own runtime library, such as retro65's `nes.lib`, is named without a path, since the linker finds it. Each keeps a project's usual folders: sources in `src/`, objects in `temp/`, the ROM in `bin/`.

```make
CA65 ?= ca65
LD65 ?= ld65

INC  = $(addprefix -I ,$(shell pak path --kind include))
LIBS = $(shell pak path --kind lib)
CFG  = $(shell pak path --kind cfg)

.PHONY: all install check clean
all: bin/hello.nes

bin/hello.nes: temp/main.o | bin
	$(LD65) -C $(CFG) -o $@ temp/main.o $(LIBS) nes.lib

temp/main.o: src/main.s .pak.json pak.lock | install temp
	$(CA65) $(INC) -o $@ $<

bin temp:
	mkdir -p $@

pak.lock: | install

install:
	pak install

check:
	pak check

clean:
	rm -rf temp bin
```

```sh
#!/bin/sh
set -e
pak install
pak check

INC=$(pak path --kind include | sed 's/^/-I /')
LIBS=$(pak path --kind lib)
CFG=$(pak path --kind cfg)

mkdir -p temp bin
ca65 $INC -o temp/main.o src/main.s
ld65 -C $CFG -o bin/rom.nes temp/main.o $LIBS nes.lib
```

The script runs under `sh` whatever the user's shell, so it behaves the same from bash or zsh.

```bat
@echo off
setlocal enabledelayedexpansion
pak install || exit /b 1
pak check || exit /b 1

set INC=
for /f "delims=" %%p in ('pak path --kind include') do set INC=!INC! -I "%%p"
set LIBS=
for /f "delims=" %%p in ('pak path --kind lib') do set LIBS=!LIBS! "%%p"
for /f "delims=" %%p in ('pak path --kind cfg') do set CFG="%%p"

if not exist temp mkdir temp
if not exist bin mkdir bin
ca65 %INC% -o temp\main.o src\main.s || exit /b 1
ld65 -C %CFG% -o bin\rom.nes temp\main.o %LIBS% nes.lib || exit /b 1
```

The Makefile uses `.pak.json` and `pak.lock` as normal prerequisites of the object file. The order-only `install` prerequisite runs `pak install` on every make, before the object recipe; with nothing changed it does nothing and leaves `pak.lock` alone, and on a clean checkout or a missing lockfile it installs. The object rebuilds and the ROM relinks, including after pulling a newer lockfile. The recursive `=` assignments defer `INC`, `LIBS` and `CFG` until make expands each recipe after its prerequisites finish. An unchanged lockfile keeps its modification time.

Switching versions or profiles is an edit to `.pak.json`. The build scripts stay the same.

### Compatibility

Every pak, whatever it holds, says what it works with. The project says what it is. pak compares the two.

```json
// a package
"compatibility": ["nes", ["anrom", "axrom"], ["retro65", "cc65@2.19"]]

// a project
"compatibility": ["nes", "retro65@0.9", "axrom"]
```

- In a package's list, every top-level entry must match (AND). Within a sub-list, any one entry is enough (OR). A plain string at the top level is a sub-list of one. The example reads: `nes` AND (`anrom` OR `axrom`) AND (`retro65` OR `cc65` 2.19 or newer).
- A project's list is plain entries describing itself.
- Entries match by exact name, plus an optional minimum version. pak defines no equivalences between names; a project can declare its own with `glossary`.

```
for each top-level entry in the package's compatibility:
    any name in it appears in the project's list (version at or above any minimum) → ok
    none does                                                                      → mismatch
either side has no compatibility → skip
```

- A mismatch installs with a warning. It never fails.

### Glossary

A project can declare which names mean the same thing to it:

```json
"glossary": {
  "lib": ["libs", "library"],
  "axrom": ["anrom"]
}
```

- Each key is the project's term. Its list holds other names that mean the same.
- It applies wherever pak matches names: kinds in `pak path --kind`, `compatibility` entries and `"for"` in alternatives.
- It applies only to the project that declares it, and is rejected at publish.

The lockfile reproduces the same package inputs. Reproducing the same output also requires the same toolchain version.

## Libraries and source packages

**Binary libraries** ship in their toolchain's format, such as a cc65 `.lib`. A library built for more than one toolchain ships each build as an alternative (see Alternatives).

**Linker configs can be part of a library's API.** libnes places its code into about 40 named segments (`STARTUP_CORE_1`, `NMI_OAM`, `IRQ_LIB` and others) that only its own `cfg/libnes-<board>.cfg` defines, so a project needs that config to link libnes. The config ships in the board's profile, and installing never edits the project's linker config. A project uses it in one of two ways:

- **In place.** libnes's configs declare per-project settings as weak symbols (`NES_CHR_BANKS`, `NES_MIRRORING`, `NES_PRG_BANKS` and others), which a project overrides from its own code. The project gets the config from `pak path @shawn/libnes --kind cfg`.
- **Copied.** A project that needs its own segments copies the config and edits it, as the library's README documents. This is how cc65 itself handles its target configs.

**Source packages** ship their own build file, such as a Makefile, and build with their own settings, not the consumer's. A client builds the source pak first, and the consumer's project links the result. The consumer's linker config still controls where everything lands in memory.

Every dependency of a source pak, peer or regular, resolves in the consuming project's graph and installs in the consuming project's `.paks/`. Run inside the package's build, `pak path` answers with the consumer's versions and locations, so a source pak's build file locates dependencies through `pak path` rather than fixed paths.

Building a source pak with a shipped Makefile runs commands its author wrote. Tools should make visible which installed paks bring their own build files.

## Commands

pak borrows npm's command names, since they are familiar to most developers. Where npm's behavior conflicts with this spec, pak keeps the name and changes the behavior. Clients that embed pak offer the same commands. pak keeps its own help module.

**Core commands**

| Command | npm equivalent | What it does |
| --- | --- | --- |
| `pak init [<name>]` | `npm init` | Write a `.pak.json` that installs as is, with the standard layout in `files`, and add `.paks/` to `.gitignore`. Asks nothing. With a name, such as `pak init @shawn/libnes`, it also writes `name` and `version` `0.1.0` |
| `pak install [<pkg>[@range]…]` | `npm install` | With no package, install what `.pak.json` lists: keep every version `pak.lock` pins and resolve only dependencies that are new or whose requirement changed. `--locked` fails instead when the lockfile is out of date, like `npm ci`. With packages, add each as a dependency, then resolve, install and update the lockfile once; if any of them can't be added, none is. With packages in a folder with no `.pak.json`, first start the project as `pak init` with no name does; that start stays if the install then fails. With no package and no `.pak.json`, there is nothing to install, and it says to run `pak init`. `--peer` adds peer dependencies. `--profile <name>` picks the profile of each named package that has profiles; one with profiles and none picked is asked for in a terminal and fails elsewhere |
| `pak remove <pkg>` | `npm uninstall` | Remove a dependency and its folder |
| `pak update [pkg]` | `npm update` | Move to the newest versions the requirements allow and rewrite the lockfile |
| `pak list` | `npm ls` | Show the resolved dependency tree |
| `pak outdated` | `npm outdated` | Show newer versions inside and outside current requirements |
| `pak search <terms>` | `npm search` | After v1. Search the registry by name, description and tags |
| `pak info <pkg>` | `npm view` | Show versions, tags, license, profiles and files for a package |
| `pak why <pkg>` | `npm explain` | Show the chain of requirements that pulled a package in |
| `pak it` | `npm pack` | Run `prepack` once approved, build `<name>.pak` at the project root, and print the file count, size and checksum. `--list` prints every file; `--allow-local` packs a package that depends on a `.pak` file; `--allow-scripts` approves `prepack` up front; `--allow-fsnames` packs names that clash on macOS or Windows, or that Windows keeps for devices |
| `pak publish` | `npm publish` | After v1. Validate, then upload |
| `pak yank <pkg>@<ver>` | `npm deprecate` | After v1. Hide a version from new resolutions. Nothing is deleted |

`pak install github:<owner>/<repo>[@range]` adds a git dependency by its tags, and `#<rev>` pins a tag, branch or commit. `pak install ../libnes/libnes.pak` and `pak install ../libnes` add from this machine (see Local packages).

A command that names a package, ref or folder that doesn't exist fails. pak never falls back to something else.

Every command reports in one shape. Each thing done is one line that starts with what happened, such as `added`, `installed` or `packed`, and a command with nothing to do prints `up to date`. A problem prints `error: <what is wrong>`, then `resolve: <what to do>` when there is a next step, and exits 1, leaving every file as it was, except a project `pak install` started. A warning prints `warning: <what>` and the command carries on.

**Install options**

| Option | What it does |
| --- | --- |
| `--locked` | Fail if `pak.lock` is out of date instead of resolving |
| `--allow-version-conflict` | Accept a version conflict and record it in `allowConflicts` |
| `--max-size` | Raise the install limits for this install |
| `--allow-fsnames` | Install names that clash on macOS or Windows, or that Windows keeps for devices, with a warning for each |

**pak-specific commands**

| Command | What it does |
| --- | --- |
| `pak path [<pkg>] --kind <kind>` | Print installed locations for build systems, like pkg-config |
| `pak verify` | Hash each installed package and name those that no longer match `pak.lock` |
| `pak check` | Report version conflicts, more than one version in one link, include path conflicts and alternatives with no match, for the paths pak produces |
| `pak create <source> <path>` | Create a new project from a template (see Templates) |
| `pak login`, `pak logout` | After v1. Publishing auth, with the publish service |

**Deliberate differences from npm**

- **`pak install` re-resolves only what it names.** Bare `npm install` both adds and re-resolves, which is the classic source of surprise lockfile changes. Bare `pak install` keeps every version `pak.lock` pins, as Cargo and pnpm do, so it is safe to run anywhere.
- **`run` and `exec` are left out,** since v1 has no consumer-side scripts.
- **`link` is left out,** since path dependencies cover it.
- **`dedupe` is left out,** since a build links only one version of each package and `"use"` chooses it.
- **`audit` is deferred** until there is an advisory database.

## Scripts

v1 defines one script, `prepack`, which runs on the author's machine before `pak it` collects files:

```json
"scripts": { "prepack": "make all" }
```

`prepack` runs only with the author's approval, given each time `pak it` runs. In a terminal, `pak it` shows the script and asks `run it? [y/N]`; any answer but `y` or `yes`, in any case, stops it before anything runs. Where nobody can answer, such as CI or an editor's build panel, `pak it --allow-scripts` approves it up front, and without the flag `pak it` stops and says so.

Approval comes only from the person running pak: an answer typed in the terminal, or `--allow-scripts` on the command they ran. No file, setting or environment variable approves a script. A `pak` started by a script refuses `--allow-scripts`, so a build can't pass approval along; it can still ask in the terminal. A script runs as the person, so pak can't stop one written to get around this: approving a script approves everything it runs, any `pak` it starts included.

Scripts that run on the consumer's machine, such as `postinstall` or a pre-build step, are deferred until after v1. They need a sandbox no pak client has yet, and install scripts are the most abused feature of other package managers. Paks that would need them ship generated files, or ship source with a build file.

The `scripts` field is reserved so consumer-side scripts can be added later without a format change. The design to carry forward:

- No script runs until the consumer approves it.
- Approval is tied to a hash of the script and the package version, and is asked again if either changes.
- Approved scripts read only their own package and write only declared outputs, with no network by default, no credentials, and time and resource limits.
- `pak install` lists every pak with scripts before anything runs.
- One sandboxed runtime, such as WebAssembly, keeps behavior identical between the browser and the CLI.

## Templates

A template is a folder laid out exactly as a new project should be, including that project's `.pak.json`. Any folder in a pak that holds a `.pak.json` can serve as one. There are no template fields.

```
$ pak create @acme/nes-platformer myproject
$ pak create @acme/nes-templates/templates/unrom ~/code/myproject
$ pak create github:acme/nes-templates/templates/unrom#v1.0 myproject
```

- The source is a pak, written as for dependencies. Anything after the two-part package name is the folder inside it to copy. Without a folder, pak copies the pak's root.
- `#` takes a git ref: a tag, a branch or a commit. With no ref, pak uses the default branch's latest commit. pak turns the ref into one commit and prints it. A name that is both a tag and a branch fails.
- The second argument is the path of the new project, relative or absolute. Its last part names the project.
- pak creates the folder, copies the template folder into it as-is, then runs `pak install` with the copied `.pak.json`.
- `pak create` only makes new projects. It fails if the target folder exists and isn't empty.
- It fails if the package, ref or folder doesn't exist, or the folder has no `.pak.json`.
- Nothing is substituted. Files are copied exactly.
- A different variant, such as another board, is a different template folder.
- The template is not a dependency of the new project and does not appear in its lockfile.

## Lockfile, registry and integrity

### Lockfile

`pak.lock` records each resolved package once, with its source and checksum, the installed checksum as `installed` when it differs, and the revision of any path or git dependency cloned from git. A path dependency's checksum covers the files copied from its folder. Overrides are recorded next to the package they replace. Aliases record which exact package each one resolved to.

```json
{
  "lockVersion": 1,
  "packages": {
    "@shawn/engine@0.1.0": { "source": "path:../engine", "git": "https://github.com/shawn/engine", "rev": "3f9a2c1" },
    "@shawn/libnes@0.1.4": { "source": "registry", "cksum": "sha256:…" },
    "@shawn/libnes@0.2.0": { "source": "registry", "cksum": "sha256:…" },
    "@acme/sfx-pack@1.0.0": { "source": "registry", "cksum": "sha256:…" }
  },
  "aliases": {
    "libnes@0.1": "@shawn/libnes@0.1.4",
    "libnes@0.2": "@shawn/libnes@0.2.0"
  }
}
```

`"use"` and `allowConflicts` live only in `.pak.json`, since they are the project's choices.

The lockfile has no dependency edges. To decide whether it is out of date, `pak install` reads the `.pak.json` inside each locked archive and checks that every requirement is satisfied and nothing locked is unreachable. All archives are fetched and checked before anything is written.

### Index record

At publish, the registry derives one index line per version, keeping what resolution and search need and adding integrity and lifecycle fields:

```json
{"name":"@shawn/libsnd","vers":"0.2.1","license":"MIT",
 "tags":["retro65","lib","nes","6502","audio"],
 "deps":{},"peerDeps":{},"cksum":"sha256:…","size":18432,"yanked":false,"sig":null}
```

### Registry layout

A registry is static files, so a local directory, a bucket and a CDN all serve it the same way:

```
config.json                          where everything else lives
index/@owner/name                    one JSON line per published version
archives/@owner/name/<version>.pak
```

Clients read `config.json` first and build every other URL from it, so moving a registry to new storage is a configuration change:

```json
{
  "pak": 1,
  "index": "index/{scope}/{name}",
  "archive": "archives/{scope}/{name}/{version}.pak",
  "api": null,
  "maxsize": 16777216
}
```

| Field | Meaning |
| --- | --- |
| `pak` | Registry protocol version, `1`. Clients reject versions they don't know |
| `index` | URL pattern for a package's index file. Must contain `{scope}` and `{name}`, and not `{version}` |
| `archive` | URL pattern for a version's archive. Must contain `{scope}`, `{name}` and `{version}` |
| `api` | Publish endpoint, or `null` for a read-only registry |
| `maxsize` | The registry's publish limit in bytes, so `pak publish` refuses an oversized package before uploading. Not the same as the install option `--max-size` |

- `{scope}`, `{name}` and `{version}` are filled in by the client. For `@shawn/libnes`, `{scope}` is `@shawn` and `{name}` is `libnes`. Other placeholders and unbalanced braces are rejected.
- Patterns resolve relative to the location of `config.json`, or may be absolute URLs, so archives can live on a separate CDN.
- `config.json` is required. A client errors if it is missing, so a local directory and a remote registry behave identically.
- Unknown fields are ignored, so later additions such as a search endpoint don't break older clients.
- Registry files are served with CORS headers, so browser-based clients can fetch them.

The CLI finds the registry through the `PAK_REGISTRY` environment variable, which points at the directory or URL containing `config.json`.

### Signatures, yanking and removal

- **Signatures.** `sig` is reserved from the first published entry and implemented in the security milestone. It covers name, version and checksum together.
- **Yanking.** A yanked version is skipped for new resolutions but still installs for any lockfile that already names it. Nothing is deleted or overwritten.
- **Removal.** A copyright takedown removes a version's archive. Its index line stays, so the version number is never used again. An install that names a removed version stops: `@acme/sfx-pack 1.0.0 was removed after a copyright claim`.

## Publish validation

The publish service rejects a pak that fails any of these checks. Clients run the same checks locally before upload.

1. The manifest parses, `pak` is a supported version, and there are no unknown fields.
2. `name`, `version`, `description` and `license` are present, and `license` uses only ids from the SPDX license list or `LicenseRef-`.
3. The version has never been published under this name.
4. The publisher owns the scope.
5. Every file named in `files` and every profile exists in the project, and `main`, if present, points into the archive.
6. No dependency is a git dependency, every path dependency has a published `version`, and `overrides`, `use` and `allowConflicts` are absent.
7. No archive entry escapes the archive root, differs from another only by case or by how an accented letter is written, or uses a Windows device name, and the archive contains no `.git/`, `.projrc` or credential files.
8. The archive is within the registry's `maxsize`, 16 MB for v1.

## Governance

### Scopes

In the registry, the first to claim an owner name, such as `@manybyte`, owns it. No names are held back before launch; manybyte claims its own like anyone else.

A git install goes by the GitHub path, `github:manybyte/libnes`, and GitHub decides who owns that. The installed package takes the name its own `.pak.json` gives.

### Asset rights

pak doesn't check who owns a package's art or music. Owners send a DMCA takedown through a link on the registry site, and the publisher can send a counter-notice through the same link. The DMCA's protection for hosts needs an agent registered with the US Copyright Office before launch.

### Board and profile names

pak keeps no list of boards. It matches only the profile name the project writes, and the format stays free of NES terms. libnes's names (`nrom`, `unrom`, `mmc1`, `mmc3`, `axrom`, `m30`) are the working example other NES packages are expected to follow.

### Multi-platform packages

One package can serve several consoles. Tags say which, and each console gets a profile:

```json
"tags": ["lib", "6502", "nes", "c64"],
"profiles": {
  "nes": ["build/lib/math-nes.lib"],
  "c64": ["build/lib/math-c64.lib"]
}
```

Separate packages per console stay possible when an author prefers them.

### Size

The publish limit is 16 MB, which holds every SNES and Genesis package measured: libraries, sound drivers and asset packs measured 0.3 to 13 MB. Neo Geo is the exception, since half its commercial games exceed 16 MB, nearly all of it art and sound. The publish limit grows when the registry serves Neo Geo, up to the install limits, without users updating pak.

## Examples

These examples are illustrative.

**libnes** ships binary libraries for six boards with debug info, and linker configs for two. Four of the six libraries are currently byte-identical, because only NROM and UNROM have board-specific code so far.

```
libnes/
├── .pak.json
├── Makefile                       prepack runs make all
├── inc/nes/*.inc               17 ca65 include files
├── include/nes/*.h                17 C headers
├── build/lib/libnes-<board>.lib   nrom, unrom, mmc1, mmc3, axrom, m30
├── cfg/libnes-<board>.cfg         nrom, unrom
├── src/                           not packed
└── temp/                          not packed
```

```json
{
  "pak": 1,
  "name": "@shawn/libnes",
  "version": "0.2.0",
  "description": "NES runtime for ca65 and cc65: startup, NMI and IRQ hooks, PPU, APU, OAM, pads, palettes and VRAM buffering",
  "license": "MIT",
  "compatibility": ["nes", ["retro65", "cc65@2.19"]],
  "tags": ["retro65", "ca65", "cc65", "lib", "nes", "6502", "nrom", "unrom", "mmc1", "mmc3", "axrom", "m30"],
  "scripts": { "prepack": "make all" },
  "files": ["inc", "include", "README.md", "LICENSE"],
  "profiles": {
    "nrom":  ["build/lib/libnes-nrom.lib", "cfg/libnes-nrom.cfg"],
    "unrom": ["build/lib/libnes-unrom.lib", "cfg/libnes-unrom.cfg"],
    "mmc1":  ["build/lib/libnes-mmc1.lib"],
    "mmc3":  ["build/lib/libnes-mmc3.lib"],
    "axrom": ["build/lib/libnes-axrom.lib"],
    "m30":   ["build/lib/libnes-m30.lib"]
  }
}
```

libnes still needs a README and LICENSE before it can publish.

**An asset pack** packs its standard `assets/` folder and needs no file list:

```json
{
  "pak": 1,
  "name": "@acme/sfx-pack",
  "version": "1.0.0",
  "description": "Explosions, lasers and a title theme for NES shooters",
  "license": "CC-BY-4.0",
  "tags": ["assets", "audio", "nes", "dmc", "tracker"]
}
```

**A project** consuming both, never published:

```json
{
  "pak": 1,
  "compatibility": ["nes", "retro65@0.9", "unrom"],
  "dependencies": {
    "@shawn/libnes": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },
    "@acme/sfx-pack": "1.0"
  }
}
```

After `pak install`:

```
project/
├── .pak.json
├── pak.lock
├── Makefile
├── src/
└── .paks/                            not in version control
    ├── .short/
    │   └── nes/
    │       ├── sys.inc → ../../@shawn/libnes/nes/sys.inc
    │       └── sys.h → ../../@shawn/libnes@0.2.0/include/nes/sys.h
    ├── @shawn/
    │   ├── libnes → libnes@0.2.0/inc
    │   └── libnes@0.2.0/
    │       ├── inc/nes/
    │       ├── include/nes/
    │       ├── build/lib/libnes-unrom.lib
    │       └── cfg/libnes-unrom.cfg
    └── @acme/sfx-pack@1.0.0/       no header folder, so no link
        └── assets/
```

Only the files `files` and the `unrom` profile name are installed.

```
$ pak path --kind include
.paks/.short
.paks

$ pak path --kind lib
.paks/@shawn/libnes@0.2.0/build/lib/libnes-unrom.lib

$ pak path --kind cfg
.paks/@shawn/libnes@0.2.0/cfg/libnes-unrom.cfg

$ pak path @acme/sfx-pack
.paks/@acme/sfx-pack@1.0.0
```

## Open questions

None.

**Moved out.** The production host is covered by a separate hosting spec. pak needs only a registry address served with CORS headers.

## Revision history

**rev 3, Oct 23, 2026.** Changes from rev 2 (Oct 17):

- **Names.** `rpm` renamed to `pak`; manifest `pak.json` renamed to `.pak.json`; `RPM_REGISTRY` to `PAK_REGISTRY`; registry key `"rpm"` to `"pak"`; catalog commands to `studio.pak.*` (in the Studio document).
- **Profiles.** Shared profile packages, the `profile` field, profile entries in the lockfile, the profile publish check and the index record's `profile` field are removed. A profile is now one build of a package, listed in `profiles`.
- **Packing.** `pack` is replaced by `files`, `profiles`, `kinds` and `exclude`, with standard folders as the default. Files aimed at the same place fail `pak it`.
- **Install layout.** `install` mappings and `--place` are removed. Packages unpack only into `.paks/@owner/<name>@<version>/`, and a link `.paks/@owner/<name>` points at the header folder of the version in use.
- **Versions.** Requirements follow Cargo: a bare version is caret, `=` is exact. Highest-version selection, with backtracking, replaces minimal version selection. `pak install <pkg>` writes exact requirements in libraries. Conflicts fail; `--allow-version-conflict` records an accepted conflict in `allowConflicts`.
- **Multiple candidates.** Several versions of a package, or same-named packages from different sources, install under aliases. A build links one; `"use"` lists the dependencies the project chooses to use. Dependency objects take `pak` and `profile`. The lockfile records aliases.
- **Peers.** Only the project's own dependencies satisfy a peer.
- **Link order.** `pak path` prints dependents first, ties in `.pak.json` order, cycles are errors. Explicit order belongs to the build file.
- **Build integration.** `pak path` answers by kind. pak knows a small set of file kinds and packages declare the rest. Alternatives in a file list replace any built-in format ranking.
- **Compatibility.** `toolchain` is replaced by `compatibility`, on both packages and projects. In a package's list, top-level entries are AND and sub-lists are OR; projects list what they are; a mismatch warns. Entries match by exact name, and pak defines no equivalences. The advisory mode and `--strict-toolchain` are removed.
- **Include forms.** The short form uses the view at `.paks/.short`. The owner form uses the version-free package link under `.paks`. When multiple header folders answer a short path, install and check warn, and a stub directs builds that include it to widen the path. Between candidates with the same package name, `"use"` decides.
- **Kinds** use an array form, are free-form with predefined names, and apply only to the package's own files.
- **Glossary.** A project maps its own terms to other names, wherever pak matches names.
- **Peers.** The copy `"use"` lists satisfies a peer. pak never installs peers on its own. Mismatches use the normal conflict mechanism.
- **Templates** are plain folders. `pak create <source> <path>` replaces `pak new`, copies a template folder as-is into a new project, and has no template fields, variants or substitution.
- **Failure.** A command naming something that doesn't exist fails, with no fallback.
- **`pak install <pkg>`** writes exact requirements in projects with a `name` and `version`, and caret ranges otherwise.
- **pak check** no longer checks linker segments, which would require reading library contents.
- **Installed files.** Unpacked read-only; the folders that hold them stay writable. `pak verify` checks them against `pak.lock` on request; nothing else does.
- **Install safety.** Fixed outcomes, no prompts.
- **Limits.** Publish limit 16 MB, set by the registry's `maxsize`. Install limits 64 MB per package, 64 MB per file, 256 MB total, with `--max-size`.
- **Git installs** from GitHub with `pak install github:…`.
- **Governance.** First-claim scopes, DMCA takedowns with removal, libnes's board names as the convention, multi-platform packages through profiles.
- **Studio.** Studio-specific material moved to its own document, including the 1.0 scope table.
- **Language neutral.** Built-in kinds and folders are conveniences. `main` map keys are free-form, and all tools get the same include roots. Clash stubs carry errors for ca65, RGBDS and C.
- **Closed.** libnes is MIT. `studio-pm` and PRD 20 are retired in favor of this spec.
