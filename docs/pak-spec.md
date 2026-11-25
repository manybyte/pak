# pak format, version 1

This document defines the files pak reads and writes:

| File | Section |
| --- | --- |
| `.pak.json`, the manifest | 2 |
| `<name>.pak`, the package archive | 3 |
| `pak.lock`, the lockfile | 4 |
| `.paks/`, the install folder | 5 |
| `config.json` and the index, the registry | 6 |

`schema/pak.schema.json` is the JSON Schema for `.pak.json` version 1.

Version 1 of each file changes only by adding optional fields. Any other change takes a new format version. A client reads every format version it has ever accepted, and rejects a version it doesn't know.

## 1. Common rules

### 1.1 Text

- Every file pak defines is UTF-8 JSON.
- A JSON object holds each key at most once.

### 1.2 Package names

A package name is `@owner/name`.

- Each part uses only lowercase `a`–`z`, `0`–`9` and `-`.
- Each part is 1 to 64 characters long.
- A part doesn't start or end with `-`, and holds no `--`.
- A part is not `con`, `prn`, `aux`, `nul`, `com0`–`com9`, `lpt0`–`lpt9`, `clock$`, `conin$` or `conout$`.

`<scope>` is `@owner`. `<short name>` is `name`.

### 1.3 Versions

A version is a Semantic Versioning 2.0 version.

A package installed from a git revision pin is identified by its commit instead: 4 to 64 hexadecimal digits.

### 1.4 Version requirements

A requirement is one or more comparators separated by commas, at most 32 in all. Each comparator is an operator and a version.

| Operator | Matches |
| --- | --- |
| none, `^` | Versions that don't change the leftmost nonzero part. `1.2` is `>=1.2.0, <2.0.0`; `0.1` is `>=0.1.0, <0.2.0`; `0.0.3` is `>=0.0.3, <0.0.4` |
| `~` | Versions that don't change the minor part. `~1.2.3` is `>=1.2.3, <1.3.0`; `~1` is `>=1.0.0, <2.0.0` |
| `=` | That version only. A partial version matches every version that starts with it |
| `>`, `>=`, `<`, `<=` | Versions in that order |
| `*`, `x`, `X` | Any version, alone or in place of a minor or patch part |

- A requirement's comparators all have to match.
- The version in a comparator may leave out its minor part, or its minor and patch parts.
- A prerelease version matches only a requirement that names a prerelease with the same `major.minor.patch`.

### 1.5 Paths

A path in a manifest uses `/` as its separator and is relative to the project root.

- A path holds no `\`, no control character, and no drive letter.
- A path doesn't start with `/`.
- A leading `./`, repeated or not, is dropped. `.` alone names the project root.
- After that, a file path holds no `.`, `..` or empty segment. A trailing `/` is allowed. File paths are the paths in `files`, `profiles`, `main`, `to` and `exclude`.
- A dependency path (`path`, `file:`) may contain `..` segments.

An archive path is a file path with no leading `./` and no trailing `/`.

### 1.6 Checksums

A checksum is `sha256:` followed by 64 lowercase hexadecimal digits.

A package checksum covers a set of files:

1. For each file, write the line `<sha256 of its bytes, lowercase hex>  <archive path>\n`, with two spaces between them.
2. Order the lines by the bytes of their paths.
3. The checksum is `sha256:` and the lowercase hex SHA-256 of all the lines joined.

## 2. Manifest: `.pak.json`

The manifest is a JSON object at the project root.

### 2.1 Fields

| Field | Type | Required |
| --- | --- | --- |
| `pak` | integer | Always |
| `name` | package name | To publish |
| `version` | version | To publish |
| `description` | string | To publish |
| `license` | string | To publish |
| `tags` | string[] | No |
| `main` | string, or object of strings | No |
| `files` | entry[] | No |
| `profiles` | object of entry[] | No |
| `kinds` | object of string[] | No |
| `exclude` | string[] | No |
| `compatibility` | (string or string[])[] | No |
| `dependencies` | object of dependency | No |
| `peerDependencies` | object of dependency | No |
| `overrides` | object of dependency | No |
| `use` | string[] | No |
| `allowConflicts` | package name[] | No |
| `glossary` | object of string[] | No |
| `scripts` | object of string | No |
| `authors` | any | No |
| `repository` | any | No |
| `homepage` | string | No |
| `readme` | string | No |

- **`pak`** is the format version: `1`.
- **`description`** is one line of at most 200 characters.
- **`license`** is an SPDX license expression.
  - Ids are joined with `AND`, `OR`, `WITH`, `+` and parentheses, and parentheses balance.
  - An id comes from the SPDX license list, or starts with `LicenseRef-`. An id outside the list is accepted locally and rejected at publish.
- **`tags`** are non-empty strings with no uppercase letter.
- **Unknown fields** produce a warning when read, and are rejected at publish.

### 2.2 `main`

`main` names a file or folder in the package: a file path, or an object mapping names chosen by the author to file paths.

```json
"main": "include/engine.h"
"main": { "c": "include/snd.h", "asm": "include/snd.inc" }
```

### 2.3 Kinds

A kind is a name for a group of file endings.

| Kind | Endings |
| --- | --- |
| `lib` | `.lib`, `.a` |
| `cfg` | `.cfg` |
| `dbg` | `.dbg` |
| `include` | `.h`, `.inc` |

`kinds` maps further kind names to endings.

```json
"kinds": { "lib": [".ilib"], "include": [".pas"], "tutorial": [".md"] }
```

- Kind names are free-form non-empty strings.
- An ending belongs to one kind only.
- A package's `kinds` apply to its own files only.

A file's kind is the kind of its ending, or the kind its entry declares.

### 2.4 Files

`files` lists the files every build of the package gets. It is also the packing list.

An entry is one of these:

- **A path string.** A folder entry takes every file under it.
- **An object** with these fields:
  - `path`, a file path (required);
  - `to`, the archive path the file or folder is placed at;
  - `kind`, the kind of every file it covers.
- **An alternatives list:** a non-empty array of path strings and objects. An object in the list may also carry `for`, a compatibility entry (2.7).

```json
"files": [
  "inc",
  { "path": "headers/", "kind": "include" },
  { "path": "build/out/fx.lib", "to": "lib/fx.lib" },
  [
    { "path": "build/lib/fx.ilib", "for": "retro65" },
    { "path": "build/lib/fx.lib" }
  ],
  "README.md",
  "LICENSE"
]
```

**Placement**

- An entry without `to` keeps its project path in the archive.
- Two files placed at one archive path are an error.

**When `files` is absent**, it is `["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"]`.

- A listed standard folder or standard file the project doesn't have is skipped.
- `include`, `inc`, `lib`, `src`, `assets` and `docs` are the standard folders. `README.md` and `LICENSE` are the standard files.

**Missing files.** Any other listed file or folder that is missing is an error.

**Header folders** are `include/`, `inc/`, and every folder entry declared with kind `include`. A package's first header folder is the first header folder `files` lists that the package has.

**Never packed:**

- `.git/`, `.paks/`, `.projrc` and credential files;
- symbolic links;
- `build/` and `temp/`, unless `files` or a profile names them.

**`.pak.json` is always packed.**

### 2.5 Exclude

`exclude` lists globs over project paths. A file a glob matches is dropped from `files` and every profile.

A glob with no `/` matches a base name in any folder.

### 2.6 Profiles

`profiles` maps a profile name to entries, in the same forms as `files`. A profile adds its files to `files` for a build that picks it.

```json
"profiles": {
  "nrom":  ["build/lib/libnes-nrom.lib", "cfg/libnes-nrom.cfg"],
  "unrom": ["build/lib/libnes-unrom.lib", "cfg/libnes-unrom.cfg"]
}
```

- A profile neither inherits from another profile nor removes a file.
- A package with profiles has no default profile.
- Every file a profile lists exists.

### 2.7 Compatibility

**A compatibility entry** is a name, optionally followed by `@` and a minimum version made of dot-separated numbers: `nes`, `cc65@2.19`.

**In a package**, `compatibility` lists conditions.

- Every top-level item has to match.
- A string item is a list of one.
- An array item matches when any one of its entries matches.

**In a project**, `compatibility` lists plain entries.

**Matching.** A package entry matches a project entry when the names are equal and the project's version is at or above the package's minimum.

- An entry with no minimum matches any version.
- A project entry with no version meets no minimum.
- Names also match through the project's `glossary` (2.10).

**Outcome**

- When either side has no `compatibility`, the check is skipped.
- A mismatch is a warning.

```json
"compatibility": ["nes", ["anrom", "axrom"], ["retro65", "cc65@2.19"]]
```

**Alternatives.** A build takes, from each alternatives list, the first alternative whose `for` matches an entry of the project's `compatibility`.

- An alternative with no `for` matches any project.
- A project with no `compatibility` matches only an alternative with no `for`.
- With no match, the list contributes no file.

### 2.8 Dependencies

`dependencies`, `peerDependencies` and `overrides` map a key to a dependency, in one of these forms:

| Form | Key | Value |
| --- | --- | --- |
| Requirement | package name | requirement string |
| Pak | package name or alias | object with `pak`, optional `profile` |
| Path | package name | object with `path`, optional `version`, `git`, `rev`, `profile` |

**`pak`** is the package's source:

| Source | Form |
| --- | --- |
| Registry | `@owner/name@<requirement>` |
| GitHub, by tags | `github:<owner>/<repo>` or `github:<owner>/<repo>@<requirement>` |
| GitHub, pinned | `github:<owner>/<repo>#<tag, branch or commit>` |
| Archive on this machine | `file:<path to a .pak>` |

**A Pak object** carries no `path`, `version`, `git` or `rev`. A key that is not a package name is an alias, and takes the Pak form.

**A Path object** carries no `pak`.

- **`path`** is a project folder.
- **`version`** is the requirement published in its place.
- **`git`** is a repository address, cloned when `path` is missing.
- **`rev`** is the revision that clone uses.

**`profile`** names the profile the project's builds use of a package that has profiles.

```json
"dependencies": {
  "@shawn/libgfx": "0.1.0",
  "libnes@0.1": { "pak": "@shawn/libnes@0.1", "profile": "unrom" },
  "libnes@0.2": { "pak": "@shawn/libnes@0.2", "profile": "unrom" },
  "libnes-git": { "pak": "github:manybyte/libnes#a1b2c3", "profile": "unrom" },
  "@shawn/engine": { "version": "0.1", "path": "../engine", "git": "https://github.com/shawn/engine", "rev": "v0.1.0" }
},
"use": ["libnes@0.2"]
```

**Git versions.** In a GitHub source:

- a tag `v<version>` or `<version>` is that version;
- other tags take no part in requirements;
- a repository with no version tags resolves `github:<owner>/<repo>` to its default branch.

**GitHub archives.** A GitHub package's archive is `<short name>.pak` at the repository root of the resolved commit.

### 2.9 Candidates and `use`

**Candidates.** Dependencies that resolve to the same package name are candidates for that package.

**`use`** lists dependency keys from `dependencies`.

- A build links one candidate per package: the one `use` lists.
- More than one candidate with none listed in `use` is an error.
- Two candidates listed in `use` for one package are an error.
- A package with one candidate needs no `use` entry.

**`allowConflicts`** lists packages whose version conflicts the project accepts. In a conflict over such a package, the project's own requirement decides the version.

**`peerDependencies`** names packages the consuming project provides in its own `dependencies`.

- Where the project has candidates for a peer, the one `use` lists provides it.
- A missing or unmatched peer is an error.

**`overrides`** maps a package name to a dependency, in any form (2.8), that replaces the package.

- Every dependency on the package, at any depth and under any alias, gets the replacement.
- An override is not a `use` pick.
- The replacement has the same package name. A different name is an error.
- A replacement whose version doesn't meet a requirement on the package is a version conflict, accepted only through `allowConflicts`.
- Overriding a package nothing depends on is an error.
- An override has no `profile`. The project's `profile` pick in `dependencies` applies to the replacement.
- Candidates an override makes the same package need no `use` entry.
- Only the project's own `overrides` apply. A dependency's `overrides` are ignored, with a warning.

### 2.10 Glossary

`glossary` maps a project term to the other names that mean the same in this project.

```json
"glossary": { "lib": ["libs", "library"], "axrom": ["anrom"] }
```

It applies to kind names, compatibility entries and `for`, in the project that declares it.

### 2.11 Scripts

`scripts` holds `prepack`, a command run on the author's machine before packing, with the author's approval each time.

Other keys are reserved.

### 2.12 Publish rules

A published manifest:

- has `name`, `version`, `description` and `license`;
- uses only SPDX list ids or `LicenseRef-` in `license`;
- has no unknown fields;
- has no `overrides`, `use`, `allowConflicts` or `glossary`;
- has no GitHub or `file:` dependency;
- has a `version` on every Path dependency.

When published:

- `path`, `git` and `rev` are dropped;
- `version` becomes the dependency's requirement.

## 3. Archive: `.pak`

A `.pak` is a zip file.

**Contents**

- `.pak.json` is at the archive root.
- Every other entry is a file at its archive path, or a folder entry ending in `/`.

**Entries**

- A file entry is stored or deflated, and not encrypted.
- No entry is a symbolic link or a special file.
- No entry path has a `..` segment, starts with `/`, or has a drive letter.
- No entry path has a `.git` segment.
- No two entries share a path.
- No path is both a file and a folder.

**Name rules.** An archive passes these rules unless it was packed or installed with `--allow-fsnames`:

- No two paths are equal when compared case-insensitively.
- No two paths are equal after Unicode normalization.
- No path segment is a Windows device name (1.2), alone or before an extension.

**Install limits**

| Limit | Default |
| --- | --- |
| Per package | 64 MB |
| Per file | 64 MB |
| Unpacked in total | 256 MB |
| Entries | 10,000 |

**Written by `pak it`**

- Entries are deflated and sorted by path.
- Each entry has the zip's default time and Unix mode `0644`.

**Archive checksum.** An archive's checksum is the package checksum (1.6) of its files.

## 4. Lockfile: `pak.lock`

The lockfile is a JSON object at the project root.

### 4.1 Fields

| Field | Type | Required |
| --- | --- | --- |
| `lockVersion` | integer | Yes |
| `packages` | object | Yes |
| `aliases` | object | No |

- **`lockVersion`** is `1`.
- **`packages`** maps `@owner/name@<version or commit>` to a record. The lockfile records each resolved package once.
- **`aliases`** maps each alias in `.pak.json` to a key of `packages`.

An unknown field at any level is an error.

### 4.2 Package records

| Field | Value |
| --- | --- |
| `source` | Where the package came from |
| `cksum` | Package checksum of all the package's files |
| `installed` | Package checksum of the files installed for the build, when it differs from `cksum` |
| `git` | The repository a Path package is cloned from |
| `rev` | The commit a GitHub or cloned Path package resolved to |

| `source` | `cksum` | `git` | `rev` |
| --- | --- | --- | --- |
| `registry` | Required | Absent | Absent |
| `github:<owner>/<repo>` | Required | Absent | Required |
| `file:<path>` | Required | Absent | Absent |
| `path:<path>` | Optional | Optional | Optional |

- A GitHub `source` carries no `@` requirement or `#` pin.
- An overridden package is recorded with its override's source.
- When `installed` is absent, the installed files' checksum is `cksum`.

### 4.3 Layout

pak writes the lockfile in one layout:

- two-space indentation;
- `lockVersion`, `packages`, `aliases` in that order;
- keys sorted;
- one package or alias per line;
- record fields in the order `source`, `cksum`, `installed`, `git`, `rev`;
- a final newline.

```json
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.3.0": { "source": "github:manybyte/libnes", "cksum": "sha256:…", "installed": "sha256:…", "rev": "a1b2c3d" },
    "@shawn/engine@0.1.0": { "source": "path:../engine", "git": "https://github.com/shawn/engine", "rev": "3f9a2c1" },
    "@shawn/libnes@0.1.4": { "source": "registry", "cksum": "sha256:…" },
    "@shawn/libnes@0.2.0": { "source": "registry", "cksum": "sha256:…" }
  },
  "aliases": {
    "libnes@0.1": "@shawn/libnes@0.1.4",
    "libnes@0.2": "@shawn/libnes@0.2.0"
  }
}
```

## 5. Install folder: `.paks/`

`.paks/` is at the project root. It holds three things.

| Entry | What it is |
| --- | --- |
| `@owner/<name>@<version or commit>/` | A package's installed files |
| `@owner/<name>` | A link to the first header folder of the candidate the build uses |
| `.short/` | The short include view |

### 5.1 Package folders

A package folder holds `.pak.json`, the files in `files`, and the picked profile's files, each at its archive path.

- Installed files are read-only. Folders stay writable.
- The package checksum (1.6) of a package folder's files equals the record's `installed`, or its `cksum` when `installed` is absent.

### 5.2 Package links

`@owner/<name>` is a relative symbolic link to `<name>@<version>/<first header folder>`. On Windows it is a directory junction.

A package with no header folder has no link. A candidate the build doesn't use has no link.

### 5.3 Short view

`.short/` holds one entry for each header file of each package the build links, at its path within its header folder.

**Links**

- A path one file answers is a relative symbolic link to that file.
- A file in the first header folder is linked through the package link: `../../@shawn/libnes/nes/sys.inc`.
- A file in a later header folder is linked through the versioned folder: `../../@shawn/libnes@0.2.0/include/nes/sys.h`.

**Stubs.** A path that more than one file answers is a stub file. Paths are compared case-insensitively. The stub holds three lines:

```text
.error "two packages have nes/sys.inc: replace your include with .include '@manybyte/libnes/nes/sys.inc' or .include '@acme/nesutil/nes/sys.inc'"
FAIL "two packages have nes/sys.inc: replace your include with INCLUDE \"@manybyte/libnes/nes/sys.inc\" or INCLUDE \"@acme/nesutil/nes/sys.inc\""
#error two packages have nes/sys.inc: replace your include with #include "@manybyte/libnes/nes/sys.inc" or #include "@acme/nesutil/nes/sys.inc"
```

**File and folder.** A header file whose path is also a folder in the view has no entry.

**Rewriting.** Each install rewrites the whole view.

### 5.4 Include forms

The include roots are `.paks/.short` and `.paks`, in that order.

| Form | Example | Reaches |
| --- | --- | --- |
| Short | `nes/sys.inc` | The short view |
| Owner | `@manybyte/libnes/nes/sys.inc` | The package link's header folder |
| Versioned | `@manybyte/libnes@0.2.1/include/nes/sys.h` | Any installed file |

### 5.5 Example

```
.paks/
├── .short/
│   └── nes/
│       ├── sys.inc → ../../@shawn/libnes/nes/sys.inc
│       └── sys.h → ../../@shawn/libnes@0.2.0/include/nes/sys.h
├── @shawn/
│   ├── libnes → libnes@0.2.0/inc
│   └── libnes@0.2.0/
│       ├── .pak.json
│       ├── inc/nes/
│       ├── include/nes/
│       ├── build/lib/libnes-unrom.lib
│       └── cfg/libnes-unrom.cfg
└── @acme/
    └── sfx-pack@1.0.0/
        ├── .pak.json
        └── assets/
```

## 6. Registry

A registry is a set of static files served with CORS headers.

### 6.1 `config.json`

`config.json` is at the registry root.

| Field | Value |
| --- | --- |
| `pak` | Registry protocol version, `1` |
| `index` | URL pattern of a package's index file. Contains `{scope}` and `{name}`, not `{version}` |
| `archive` | URL pattern of a version's archive. Contains `{scope}`, `{name}` and `{version}` |
| `api` | Publish endpoint, or `null` |
| `maxsize` | Publish limit in bytes |

**Patterns**

- A pattern is relative to `config.json`, or an absolute URL.
- `{scope}` is `@owner`, `{name}` is the short name, and `{version}` is the version.
- No other placeholder, and no unbalanced brace, is allowed.

**Unknown fields** are ignored.

```json
{
  "pak": 1,
  "index": "index/{scope}/{name}",
  "archive": "archives/{scope}/{name}/{version}.pak",
  "api": null,
  "maxsize": 16777216
}
```

### 6.2 Index

A package's index file holds one JSON object per line, one line per published version.

| Field | Value |
| --- | --- |
| `name` | Package name |
| `vers` | Version |
| `license` | License expression |
| `tags` | Tags |
| `deps` | `dependencies`, as published |
| `peerDeps` | `peerDependencies` |
| `cksum` | Package checksum of the archive's files |
| `size` | Archive size in bytes |
| `yanked` | `true` when the version is yanked |
| `sig` | Signature over name, version and checksum, or `null` |

```json
{"name":"@shawn/libsnd","vers":"0.2.1","license":"MIT","tags":["lib","nes"],"deps":{},"peerDeps":{},"cksum":"sha256:…","size":18432,"yanked":false,"sig":null}
```

**Index rules**

- A yanked version is skipped by new resolutions. It still resolves for a lockfile that names it.
- A version whose archive was taken down doesn't resolve.
- A version is published once and never changes.
