# Update local archives and folders

```json given libnes/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given libnes/inc/nes/sys.inc
; libnes 0.2.1 sys
```

```json given libsnd/.pak.json
{ "pak": 1, "name": "@manybyte/libsnd", "version": "1.0.0", "files": ["inc"] }
```

```text given libsnd/inc/snd/sys.inc
; libsnd 1.0.0 sys
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../libsnd
$ pak it
packed libsnd.pak: @manybyte/libsnd 1.0.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak ../libsnd
added libnes: @manybyte/libnes 0.2.1 (../libnes/libnes.pak)
added @manybyte/libsnd 1.0.0 (../libsnd)
$ (readlink .paks/@manybyte/libnes && readlink .paks/@manybyte/libsnd) > links-before
$ cp pak.lock lock-before
```

```text given libnes/inc/nes/sys.inc
; libnes fixed
```

```text given libsnd/inc/snd/sys.inc
; libsnd fixed
```

```console
$ cd ../libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak update missing
error: missing is not a dependency of this project
[exit 1]
$ cmp pak.lock lock-before
$ pak update libnes
updated @manybyte/libnes 0.2.1: ../libnes/libnes.pak changed
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes fixed
$ cat .paks/@manybyte/libsnd/snd/sys.inc
; libsnd 1.0.0 sys
$ (readlink .paks/@manybyte/libnes && readlink .paks/@manybyte/libsnd) > links-after && cmp links-before links-after
$ pak update @manybyte/libnes
up to date
$ pak update
updated @manybyte/libsnd 1.0.0: ../libsnd changed
$ cat .paks/@manybyte/libsnd/snd/sys.inc
; libsnd fixed
$ pak update
up to date
$ pak install
up to date
$ (readlink .paks/@manybyte/libnes && readlink .paks/@manybyte/libsnd) > links-after && cmp links-before links-after
```

```json expect project/pak.lock
{ "lockVersion": 1, "packages": { "@manybyte/libnes@0.2.1": { "source": "file:../libnes/libnes.pak", "cksum": "sha256:[..]" }, "@manybyte/libsnd@1.0.0": { "source": "path:../libsnd", "cksum": "sha256:[..]" } }, "aliases": { "libnes": "@manybyte/libnes@0.2.1" } }
```

