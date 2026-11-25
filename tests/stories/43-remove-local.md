# Remove packages from this machine

```json given libnes/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given libnes/inc/nes/sys.inc
; libnes 0.2.1 sys
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak
added libnes: @manybyte/libnes 0.2.1 (../libnes/libnes.pak)
$ test ! -w .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
$ pak remove libnes
removed libnes (@manybyte/libnes 0.2.1)
```

```json expect project/.pak.json
{ "pak": 1, "dependencies": {} }
```

```json expect project/pak.lock
{ "lockVersion": 1, "packages": {}, "aliases": {} }
```

```text tree project/.paks
```

```console
$ test ! -e .paks/@manybyte
$ pak remove libnes
error: libnes is not a dependency of this project
[exit 1]
$ pak install ../libnes
added @manybyte/libnes 0.2.1 (../libnes)
$ pak remove @manybyte/libnes
removed @manybyte/libnes (@manybyte/libnes 0.2.1)
$ pak install ../libnes/libnes.pak
added libnes: @manybyte/libnes 0.2.1 (../libnes/libnes.pak)
$ rm ../libnes/libnes.pak
$ pak remove @manybyte/libnes
removed libnes (@manybyte/libnes 0.2.1)
$ pak remove @manybyte/libnes
error: @manybyte/libnes is not a dependency of this project
[exit 1]
$ test ! -e .paks/@manybyte
```

```json expect project/.pak.json
{ "pak": 1, "dependencies": {} }
```

```json expect project/pak.lock
{ "lockVersion": 1, "packages": {}, "aliases": {} }
```

```text tree project/.paks
```
