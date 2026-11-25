# Check include warnings again

Two packages ship the same header, and a third ships an extensionless header named like
a folder. Install and check say the same warnings, and both succeed.

```json given first/.pak.json
{ "pak": 1, "name": "@manybyte/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given first/inc/nes/sys.inc
; libnes sys
```

```json given second/.pak.json
{ "pak": 1, "name": "@acme/nesutil", "version": "1.0.0", "files": ["inc"] }
```

```text given second/inc/nes/sys.inc
; nesutil sys
```

```json given third/.pak.json
{ "pak": 1, "name": "@acme/nesx", "version": "1.0.0", "files": ["inc"] }
```

```text given third/inc/nes
; extensionless header
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd first
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../second
$ pak it
packed nesutil.pak: @acme/nesutil 1.0.0, 2 files, [..] bytes
sha256:[..]
$ cd ../third
$ pak it
packed nesx.pak: @acme/nesx 1.0.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../first/libnes.pak ../second/nesutil.pak ../third/nesx.pak
warning: two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead
warning: nes is a folder in another package: write @acme/nesx/nes
added libnes: @manybyte/libnes 0.2.1 (../first/libnes.pak)
added nesutil: @acme/nesutil 1.0.0 (../second/nesutil.pak)
added nesx: @acme/nesx 1.0.0 (../third/nesx.pak)
$ pak check
warning: two packages have nes/sys.inc: include "@manybyte/libnes/nes/sys.inc" or "@acme/nesutil/nes/sys.inc" instead
warning: nes is a folder in another package: write @acme/nesx/nes
$ pak path --kind include
.paks/.short
.paks
$ test -d .paks/.short/nes && test ! -f .paks/.short/nes
$ cat .paks/@acme/nesx/nes
; extensionless header
```
