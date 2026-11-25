# Refuse two local sources of one package version

```json given libnes/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given libnes/inc/nes/sys.inc
; libnes 0.2.1 sys
```

```json given fork/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given fork/inc/nes/sys.inc
; libnes 0.2.1 sys
```

```json given project/.pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "file:../libnes/libnes.pak" }, "libnes-fix": { "pak": "file:../fork/libnes.pak" } }, "use": ["libnes"] }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../fork
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install
error: two sources hold @manybyte/libnes 0.2.1:
  libnes      file:../libnes/libnes.pak
  libnes-fix  file:../fork/libnes.pak
resolve: the fork needs its own name in its .pak.json, such as @shawn/libnes; or keep only one of them
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
```

```json expect project/.pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "file:../libnes/libnes.pak" }, "libnes-fix": { "pak": "file:../fork/libnes.pak" } }, "use": ["libnes"] }
```

```json given project/.pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "file:../libnes/libnes.pak" }, "@manybyte/libnes": { "path": "../fork" } } }
```

```console
$ pak install
error: two sources hold @manybyte/libnes 0.2.1:
  libnes            file:../libnes/libnes.pak
  @manybyte/libnes  path:../fork
resolve: the fork needs its own name in its .pak.json, such as @shawn/libnes; or keep only one of them
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
```

