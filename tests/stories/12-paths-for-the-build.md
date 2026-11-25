# Paths for the build

<!-- fixture: github-libnes -->

A Makefile asks pak for the include roots. Both short paths work from `.paks/.short`.
From `.paks`, the owner form reaches the first header folder, and the versioned path
reaches the C header in the second folder.

```json given .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" } } }
```

```console
$ pak install
installed @manybyte/libnes 0.2.1, profile unrom
$ pak path --kind include
.paks/.short
.paks
$ readlink .paks/.short/nes/sys.inc
../../@manybyte/libnes/nes/sys.inc
$ readlink .paks/.short/nes/sys.h
../../@manybyte/libnes@0.2.1/include/nes/sys.h
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.2.1 sys
$ cat .paks/@manybyte/libnes@0.2.1/include/nes/sys.h
/* libnes 0.2.1 sys */
$ for root in $(pak path --kind include); do test ! -f "$root/libnes/nes/sys.inc" || exit 1; done
$ pak path --kind lib
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
$ pak path --kind cfg
.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
$ pak path @manybyte/libnes
.paks/@manybyte/libnes@0.2.1
```

A kind no package ships prints nothing and succeeds, so a build can always ask. A package the
project doesn't have is an error.

```console
$ pak path --kind dbg
$ pak path @manybyte/famistudio
error: @manybyte/famistudio isn't installed
[exit 1]
```

Switching boards is one edit to `.pak.json`; the build file stays the same.

```json given .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "nrom" } } }
```

```console
$ pak install
installed @manybyte/libnes 0.2.1, profile nrom (was unrom)
$ pak path --kind lib
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-nrom.lib
```
