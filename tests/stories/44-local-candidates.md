# Pick and switch local candidates

```json given old/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.1.4", "files": ["inc"] }
```

```text given old/inc/nes/sys.inc
; libnes 0.1.4 sys
```

```json given new/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given new/inc/nes/sys.inc
; libnes 0.2.1 sys
```

```json given project/.pak.json
{ "pak": 1, "dependencies": { "libnes@0.1": { "pak": "file:../old/libnes.pak" }, "libnes@0.2": { "pak": "file:../new/libnes.pak" } } }
```

```console
$ cd old
$ pak it
packed libnes.pak: @manybyte/libnes 0.1.4, 2 files, [..] bytes
sha256:[..]
$ cd ../new
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install
error: libnes@0.1 and libnes@0.2 are both @manybyte/libnes, and a build can use only one libnes
resolve: list one of them in "use"
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
```

```json given project/.pak.json
{ "pak": 1, "dependencies": { "libnes@0.1": { "pak": "file:../old/libnes.pak" }, "libnes@0.2": { "pak": "file:../new/libnes.pak" } }, "use": ["libnes@0.2"] }
```

```console
$ pak install
installed @manybyte/libnes 0.1.4 (as libnes@0.1)
installed @manybyte/libnes 0.2.1 (as libnes@0.2)
$ readlink .paks/@manybyte/libnes
libnes@0.2.1/inc
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.2.1 sys
$ cp pak.lock lock-before
$ touch -t 200001010000 pak.lock
$ pak install
up to date
$ test pak.lock -ot lock-before
```

```json expect project/pak.lock
{ "lockVersion": 1, "packages": { "@manybyte/libnes@0.1.4": { "source": "file:../old/libnes.pak", "cksum": "sha256:[..]" }, "@manybyte/libnes@0.2.1": { "source": "file:../new/libnes.pak", "cksum": "sha256:[..]" } }, "aliases": { "libnes@0.1": "@manybyte/libnes@0.1.4", "libnes@0.2": "@manybyte/libnes@0.2.1" } }
```

```text tree project/.paks
project/.paks/.short/nes/sys.inc
project/.paks/@manybyte/libnes
project/.paks/@manybyte/libnes@0.1.4/.pak.json
project/.paks/@manybyte/libnes@0.1.4/inc/nes/sys.inc
project/.paks/@manybyte/libnes@0.2.1/.pak.json
project/.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
```

```json given project/.pak.json
{ "pak": 1, "dependencies": { "libnes@0.1": { "pak": "file:../old/libnes.pak" }, "libnes@0.2": { "pak": "file:../new/libnes.pak" } }, "use": ["libnes@0.1"] }
```

```console
$ pak install
switched to @manybyte/libnes 0.1.4 (as libnes@0.1)
$ readlink .paks/@manybyte/libnes
libnes@0.1.4/inc
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.1.4 sys
$ cmp pak.lock lock-before
$ test pak.lock -ot lock-before
$ pak install --locked
up to date
$ pak check
```

```console
$ pak remove libnes@0.2
removed libnes@0.2 (@manybyte/libnes 0.2.1)
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.1.4 sys
$ test -e .paks/@manybyte/libnes@0.2.1
[exit 1]
$ pak remove @manybyte/libnes
removed libnes@0.1 (@manybyte/libnes 0.1.4)
```

```json expect project/.pak.json
{ "pak": 1, "dependencies": {}, "use": [] }
```

```json expect project/pak.lock
{ "lockVersion": 1, "packages": {}, "aliases": {} }
```

