# Override a dependency’s dependency

<!-- fixture: github-libgfx-sprites -->

Sprites wants libnes from GitHub under the alias `libnes`. The project uses a fixed copy of
that same release and keeps it across reinstalls.

```text given github/manybyte/libnes/refs
default main
main 3c4d5e6
v0.2.1 3c4d5e6
```

```json given github/manybyte/libnes/3c4d5e6/.pak.json
{"pak":1,"name":"@manybyte/libnes","version":"0.2.1","files":["inc"]}
```

```text given github/manybyte/libnes/3c4d5e6/inc/nes/sys.inc
; GitHub libnes
```

```json given patches/libnes/.pak.json
{"pak":1,"name":"@manybyte/libnes","version":"0.2.1","files":["inc"]}
```

```text given patches/libnes/inc/nes/sys.inc
; fixed libnes
```

```json given extra/.pak.json
{"pak":1,"name":"@acme/extra","version":"1.0.0","files":[]}
```

```json given .pak.json
{"pak":1,"dependencies":{"sprites":{"pak":"github:manybyte/sprites@0.3"},"@acme/extra":{"path":"extra"}},
 "overrides":{"@manybyte/libnes":{"path":"patches/libnes"}}}
```

```console
$ pak install
installed @acme/extra 1.0.0
installed @manybyte/libnes 0.2.1
installed @manybyte/sprites 0.3.0
$ pak path @manybyte/libnes
.paks/@manybyte/libnes@0.2.1
$ cat "$(pak path @manybyte/libnes)/inc/nes/sys.inc"
; fixed libnes
$ pak install
up to date
```

```console
$ pak update
up to date
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; fixed libnes
$ grep -o 'path:patches/libnes' pak.lock
path:patches/libnes
$ pak remove @acme/extra
removed @acme/extra (@acme/extra 1.0.0)
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; fixed libnes
$ grep -o 'path:patches/libnes' pak.lock
path:patches/libnes
$ pak why @manybyte/libnes
overridden @manybyte/libnes 0.2.1 from path:patches/libnes
```

```json expect pak.lock
{"lockVersion":1,"packages":{
  "@manybyte/libnes@0.2.1":{"source":"path:patches/libnes","cksum":"sha256:[..]"},
  "@manybyte/sprites@0.3.0":{"source":"github:manybyte/sprites","cksum":"sha256:[..]","rev":"5e6f7a8"}
},"aliases":{"sprites":"@manybyte/sprites@0.3.0"}}
```

```json given .pak.json
{"pak":1,"dependencies":{"sprites":{"pak":"github:manybyte/sprites@0.3"}}}
```

```console
$ pak install
...
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; GitHub libnes
$ grep -o 'github:manybyte/libnes' pak.lock
github:manybyte/libnes
```

A replacement must hold the package named in the override, and the graph must depend on it.

```json given wrong/.pak.json
{"pak":1,"name":"@shawn/libnes","version":"0.2.1","files":[]}
```

```json given failures/.pak.json
{"pak":1,"dependencies":{"sprites":{"pak":"github:manybyte/sprites@0.3"}},
 "overrides":{"@manybyte/libnes":{"path":"../wrong"}}}
```

```console
$ cd failures
$ pak install
error: ../wrong holds @shawn/libnes, not @manybyte/libnes
resolve: point "@manybyte/libnes" in "overrides" at a copy of @manybyte/libnes
[exit 1]
$ test ! -e pak.lock && test ! -e .paks
```

```json given failures/.pak.json
{"pak":1,"overrides":{"@manybyte/libnes":{"path":"../patches/libnes"}}}
```

```console
$ pak install
error: nothing depends on @manybyte/libnes
resolve: remove "@manybyte/libnes" from "overrides" in .pak.json
[exit 1]
$ test ! -e pak.lock && test ! -e .paks
```

The replacement version is checked against the dependent’s requirement. The flag accepts the
conflict and records the decision.

```json given failures/.pak.json
{"pak":1,"dependencies":{"libgfx":{"pak":"github:manybyte/libgfx@0.1"}},
 "overrides":{"@manybyte/libnes":{"path":"../patches/libnes"}}}
```

```console
$ pak install
error: libgfx and .pak.json want different libnes
  libgfx → @manybyte/libnes 0.2.0
  .pak.json → @manybyte/libnes 0.2.1
resolve: one build links one libnes; if one version works for both, install again with --allow-version-conflict
[exit 1]
$ test ! -e pak.lock && test ! -e .paks
$ pak install --allow-version-conflict
warning: libgfx was built for @manybyte/libnes 0.2.0, using 0.2.1
installed @manybyte/libgfx 0.1.0
installed @manybyte/libnes 0.2.1
```

```json expect failures/.pak.json
{"pak":1,"dependencies":{"libgfx":{"pak":"github:manybyte/libgfx@0.1"}},
 "overrides":{"@manybyte/libnes":{"path":"../patches/libnes"}},
 "allowConflicts":["@manybyte/libnes"]}
```

Both aliases resolve to one replacement. The dependency’s own override is ignored.

```json given engine/.pak.json
{"pak":1,"name":"@shawn/engine","version":"1.0.0","files":[],
 "overrides":{"@manybyte/libnes":{"path":"missing"}}}
```

```json given candidates/.pak.json
{"pak":1,"dependencies":{
  "@shawn/engine":{"path":"../engine"},
  "low":{"pak":"@manybyte/libnes@0.2"},
  "high":{"pak":"github:manybyte/libnes@=0.2.1"}
},"overrides":{"@manybyte/libnes":{"path":"../patches/libnes"}}}
```

```console
$ cd ../candidates
$ pak install
warning: ignored overrides in @shawn/engine: only the project's own apply
...
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; fixed libnes
```

```json expect candidates/pak.lock
{"lockVersion":1,"packages":{
  "@manybyte/libnes@0.2.1":{"source":"path:../patches/libnes","cksum":"sha256:[..]"},
  "@shawn/engine@1.0.0":{"source":"path:../engine","cksum":"sha256:[..]"}
},"aliases":{"high":"@manybyte/libnes@0.2.1","low":"@manybyte/libnes@0.2.1"}}
```

An unpinned dependency accepts an override with a prerelease version.

```json given patches/beta/.pak.json
{"pak":1,"name":"@manybyte/libnes","version":"0.3.0-beta.1","files":[]}
```

```json given beta/.pak.json
{"pak":1,"dependencies":{"libnes":{"pak":"github:manybyte/libnes"}},
 "overrides":{"@manybyte/libnes":{"path":"../patches/beta"}}}
```

```console
$ cd ../beta
$ pak install
installed @manybyte/libnes 0.3.0-beta.1
```

```json expect beta/pak.lock
{"lockVersion":1,"packages":{
  "@manybyte/libnes@0.3.0-beta.1":{"source":"path:../patches/beta","cksum":"sha256:[..]"}
},"aliases":{"libnes":"@manybyte/libnes@0.3.0-beta.1"}}
```

The replacement may come from a GitHub fork or a `.pak` file.

```text given github/shawn/libnes/refs
default main
main 9a8b7c6
v0.2.1 9a8b7c6
```

```json given github/shawn/libnes/9a8b7c6/.pak.json
{"pak":1,"name":"@manybyte/libnes","version":"0.2.1","files":["inc"]}
```

```text given github/shawn/libnes/9a8b7c6/inc/nes/sys.inc
; forked libnes
```

```json given fork/.pak.json
{"pak":1,"dependencies":{"sprites":{"pak":"github:manybyte/sprites@0.3"}},
 "overrides":{"@manybyte/libnes":{"pak":"github:shawn/libnes@0.2"}}}
```

```console
$ cd ../fork
$ pak install
warning: github:shawn/libnes calls itself @manybyte/libnes, but the repo belongs to shawn
installed @manybyte/libnes 0.2.1
installed @manybyte/sprites 0.3.0
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; forked libnes
$ grep -o 'github:shawn/libnes' pak.lock
github:shawn/libnes
```

```json given packed/.pak.json
{"pak":1,"dependencies":{"sprites":{"pak":"github:manybyte/sprites@0.3"}},
 "overrides":{"@manybyte/libnes":{"pak":"file:libnes.pak"}}}
```

```console
$ cd ../patches/libnes
$ pak it
...
$ cp libnes.pak ../../packed/
$ cd ../../packed
$ pak install
installed @manybyte/libnes 0.2.1
installed @manybyte/sprites 0.3.0
$ cat .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
; fixed libnes
$ grep -o 'file:libnes.pak' pak.lock
file:libnes.pak
```
