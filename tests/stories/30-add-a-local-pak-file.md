# Add a local pak file

<!-- fixture: libnes-project in libnes -->

libnes is being worked on next to the project. Its author packs it, and the project installs that
file exactly as it would a release, before anything goes to GitHub.

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (../libnes/libnes.pak)
```

```json expect project/.pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "file:../libnes/libnes.pak", "profile": "unrom" }
  }
}
```

```json expect project/pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "file:../libnes/libnes.pak", "cksum": "sha256:[..]", "installed": "sha256:[..]" }
  },
  "aliases": { "libnes": "@manybyte/libnes@0.2.1" }
}
```

```text tree project/.paks
project/.paks/.short/nes/sys.h
project/.paks/.short/nes/sys.inc
project/.paks/@manybyte/libnes
project/.paks/@manybyte/libnes@0.2.1/.pak.json
project/.paks/@manybyte/libnes@0.2.1/LICENSE
project/.paks/@manybyte/libnes@0.2.1/README.md
project/.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
project/.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
project/.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
project/.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

A fix to libnes, packed again, reaches the project on its next install. CI, installing with
`--locked`, stops until `pak.lock` is updated.

```text given libnes/inc/nes/sys.inc
; libnes 0.2.1 sys, fixed
```

```console
$ cd ../libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install --locked
error: ../libnes/libnes.pak changed since pak.lock was written
resolve: pak install
[exit 1]
$ pak install
updated @manybyte/libnes 0.2.1: ../libnes/libnes.pak changed
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.2.1 sys, fixed
$ pak install ../libnes/libnse.pak
error: there's no ../libnes/libnse.pak
[exit 1]
```

A library that depends on the local file can't be packed: whoever installs it wouldn't have
that file.

```json given libgfx/.pak.json
{
  "pak": 1,
  "name": "@manybyte/libgfx",
  "version": "0.1.0",
  "license": "MIT",
  "files": ["include"],
  "dependencies": { "libnes": { "pak": "file:../libnes/libnes.pak" } }
}
```

```text given libgfx/include/libgfx.h
/* libgfx */
```

```console
$ cd ../libgfx
$ pak it
error: libgfx depends on ../libnes/libnes.pak, a file only this machine has
resolve: depend on github:manybyte/libnes@0.2 instead
[exit 1]
$ test -e libgfx.pak
[exit 1]
```
