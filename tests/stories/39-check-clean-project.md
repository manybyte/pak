# Check a clean project

A clean project is quiet, before and after installing a local archive. Check reads the
installed package even after the source archive is gone.

```json given library/.pak.json
{ "pak": 1, "name": "@manybyte/clean", "version": "1.0.0", "files": ["inc"] }
```

```text given library/inc/clean.inc
; clean
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd library
$ pak it
packed clean.pak: @manybyte/clean 1.0.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../library/clean.pak
added clean: @manybyte/clean 1.0.0 (../library/clean.pak)
$ rm ../library/clean.pak
$ pak check
$ pak verify
verified @manybyte/clean 1.0.0
$ mkdir ../empty
$ cd ../empty
```

```json given empty/.pak.json
{ "pak": 1 }
```

```console
$ pak check
```
