# Version conflict

<!-- fixture: github-libnes -->
<!-- fixture: github-libgfx-sprites -->

libgfx was built against libnes 0.2.0 exactly, and sprites against 0.2.1. One build links one
libnes, so the install stops and shows each chain.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libgfx": { "pak": "github:manybyte/libgfx@0.1" },
    "sprites": { "pak": "github:manybyte/sprites@0.3" }
  }
}
```

```console
$ pak install
error: libgfx and sprites want different libnes
  libgfx → @manybyte/libnes 0.2.0
  sprites → @manybyte/libnes 0.2.1
resolve: one build links one libnes; if one version works for both, install again with --allow-version-conflict
[exit 1]
$ test -e .paks
[exit 1]
```

The developer knows 0.2.1 works for both. The flag installs the project's own pick, the newest
0.2, and records the decision so teammates don't need the flag.

```console
$ pak install --allow-version-conflict
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
installed @manybyte/libgfx 0.1.0
installed @manybyte/libnes 0.2.1, profile unrom
installed @manybyte/sprites 0.3.0
```

```json expect .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libgfx": { "pak": "github:manybyte/libgfx@0.1" },
    "sprites": { "pak": "github:manybyte/sprites@0.3" }
  },
  "allowConflicts": ["@manybyte/libnes"]
}
```

Every later install still warns, and `pak check` keeps reporting it as a warning.

```console
$ pak install
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
up to date
$ pak check
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
```

A peer must be the project's own dependency. Missing peers still fail with the flag; a
version mismatch needs explicit acceptance, which later installs remember and warn about.

```json given peer-driver/.pak.json
{
  "pak": 1,
  "name": "@manybyte/driver",
  "version": "1.0.0",
  "files": ["include"],
  "peerDependencies": { "@manybyte/libnes": "=0.2.0" }
}
```

```text given peer-driver/include/driver.h
/* driver */
```

```json given peer-project/.pak.json
{
  "pak": 1,
  "dependencies": { "@manybyte/driver": { "path": "../peer-driver" } }
}
```

```console
$ cd peer-project
$ pak install --allow-version-conflict
error: driver needs @manybyte/libnes, but this project does not depend on it
resolve: pak install @manybyte/libnes
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
```

```json expect peer-project/.pak.json
{
  "pak": 1,
  "dependencies": { "@manybyte/driver": { "path": "../peer-driver" } }
}
```

```json given peer-project/.pak.json
{
  "pak": 1,
  "dependencies": {
    "@manybyte/driver": { "path": "../peer-driver" },
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak install
error: .pak.json and driver want different libnes
  .pak.json → @manybyte/libnes 0.2.1
  driver → @manybyte/libnes 0.2.0
resolve: one build links one libnes; if one version works for both, install again with --allow-version-conflict
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
$ pak install --allow-version-conflict
warning: driver was built for @manybyte/libnes 0.2.0, using 0.2.1
installed @manybyte/driver 1.0.0
installed @manybyte/libnes 0.2.1, profile unrom
$ pak install
warning: driver was built for @manybyte/libnes 0.2.0, using 0.2.1
up to date
```

```json expect peer-project/.pak.json
{
  "pak": 1,
  "dependencies": {
    "@manybyte/driver": { "path": "../peer-driver" },
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  },
  "allowConflicts": ["@manybyte/libnes"]
}
```
