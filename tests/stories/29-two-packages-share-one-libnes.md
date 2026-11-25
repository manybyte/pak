# Two packages share one libnes

<!-- fixture: github-libnes -->
<!-- fixture: github-libgfx-sprites -->

The project wants libnes 0.2, and so does hud, a library the project uses. One version satisfies
both, so pak installs libnes once.

```text given github/manybyte/hud/refs
default main
main 8d8d8d8
v0.1.0 8d8d8d8
```

```json given github/manybyte/hud/8d8d8d8/.pak.json
{
  "pak": 1,
  "name": "@manybyte/hud",
  "version": "0.1.0",
  "description": "Score and lives display",
  "license": "MIT",
  "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2.0" } }
}
```

```text given github/manybyte/hud/8d8d8d8/include/hud.h
/* hud */
```

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "hud": { "pak": "github:manybyte/hud@0.1" }
  }
}
```

```console
$ pak install
installed @manybyte/hud 0.1.0
installed @manybyte/libnes 0.2.1, profile unrom
$ pak why @manybyte/libnes
required this project → libnes wants github:manybyte/libnes@0.2 → @manybyte/libnes 0.2.1
required this project → hud wants github:manybyte/hud@0.1 → @manybyte/hud 0.1.0 → libnes wants github:manybyte/libnes@0.2.0 → @manybyte/libnes 0.2.1
$ pak path --kind include
.paks/.short
.paks
```

```text tree .paks
.paks/.short/hud.h
.paks/.short/nes/sys.h
.paks/.short/nes/sys.inc
.paks/@manybyte/hud
.paks/@manybyte/hud@0.1.0/.pak.json
.paks/@manybyte/hud@0.1.0/include/hud.h
.paks/@manybyte/libnes
.paks/@manybyte/libnes@0.2.1/.pak.json
.paks/@manybyte/libnes@0.2.1/LICENSE
.paks/@manybyte/libnes@0.2.1/README.md
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

A revision-pinned package's requirement still limits a shared project alias. The newest
version that satisfies both requirements is 0.2.0 (spec lines 216–224).

```text given github/acme/pinned/refs
default main
main 123abcd
```

```json given github/acme/pinned/123abcd/.pak.json
{"pak":1,"name":"@acme/pinned","version":"1.0.0","files":[],"dependencies":{"libnes":{"pak":"github:manybyte/libnes@=0.2.0"}}}
```

```json given pinned-project/.pak.json
{"pak":1,"dependencies":{"pinned":{"pak":"github:acme/pinned#main"},"libnes":{"pak":"github:manybyte/libnes@0.2","profile":"unrom"}}}
```

```console
$ cd pinned-project
$ pak install
installed @acme/pinned 123abcd
installed @manybyte/libnes 0.2.0, profile unrom
$ test -f .paks/@acme/pinned@123abcd/.pak.json && test -f .paks/@manybyte/libnes@0.2.0/.pak.json
$ test ! -e .paks/@manybyte/libnes@0.2.1
$ pak install --locked
up to date
$ cd ..
```

Adding a package resolves it with the project's chosen shared version, including when
the new package brings conflicting transitive requirements.

```text given github/manybyte/bundle/refs
default main
main abc9876
v1.0.0 abc9876
```

```json given github/manybyte/bundle/abc9876/.pak.json
{"pak":1,"name":"@manybyte/bundle","version":"1.0.0","description":"Graphics bundle","license":"MIT","files":[],"dependencies":{"libgfx":{"pak":"github:manybyte/libgfx@0.1"},"sprites":{"pak":"github:manybyte/sprites@0.3"}}}
```

```console
$ pak install github:manybyte/bundle --allow-version-conflict
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
added bundle: @manybyte/bundle 1.0.0 (tag v1.0.0)
installed @manybyte/libgfx 0.1.0
installed @manybyte/sprites 0.3.0
$ pak install --locked
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
up to date
```

A local package's requirements participate in the same build, including a dependency whose
alias is also a project dependency (spec lines 216–224 and 230).

```json given local-consumer/.pak.json
{"pak":1,"name":"@acme/consumer","version":"1.0.0","files":[],"dependencies":{"libnes":{"pak":"github:manybyte/libnes@=0.2.0"}}}
```

```json given local-project/.pak.json
{"pak":1,"dependencies":{"@acme/consumer":{"path":"../local-consumer"},"libnes":{"pak":"github:manybyte/libnes@=0.2.1","profile":"unrom"}}}
```

```console
$ cd local-project
$ pak install
error: .pak.json and consumer want different libnes
  .pak.json → @manybyte/libnes 0.2.1
  consumer → @manybyte/libnes 0.2.0
resolve: one build links one libnes; if one version works for both, install again with --allow-version-conflict
[exit 1]
$ test ! -e .paks && test ! -e pak.lock
$ cd ..
```

A tagged dependency can itself depend on a branch pin; that dependency is installed too.

```text given github/acme/branch/refs
default main
main abc1234
```

```json given github/acme/branch/abc1234/.pak.json
{"pak":1,"name":"@acme/branch","version":"1.0.0","files":[]}
```

```text given github/acme/parent/refs
default main
main def5678
v1.0.0 def5678
```

```json given github/acme/parent/def5678/.pak.json
{"pak":1,"name":"@acme/parent","version":"1.0.0","files":[],"dependencies":{"branch":{"pak":"github:acme/branch#main"}}}
```

```json given branch-project/.pak.json
{"pak":1,"dependencies":{"parent":{"pak":"github:acme/parent@1"}}}
```

```console
$ (cd github/acme/branch/abc1234 && pak it >/dev/null)
$ (cd github/acme/parent/def5678 && pak it >/dev/null)
$ cd branch-project
$ pak install
installed @acme/branch abc1234
installed @acme/parent 1.0.0
$ test -f .paks/@acme/branch@abc1234/.pak.json
$ cd ..
```
