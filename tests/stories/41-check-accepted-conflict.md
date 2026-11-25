# Check an accepted version conflict

The project has already recorded allowConflicts. Check reads the exact version a library
was built for and the version in use, and reports the accepted difference.

```json given libnes/.pak.json
{ "pak": 1, "name": "@shawn/libnes", "version": "0.2.1", "files": ["inc"] }
```

```text given libnes/inc/nes.inc
; libnes
```

```json given libgfx/.pak.json
{
  "pak": 1, "name": "@shawn/libgfx", "version": "0.1.0", "files": ["inc"],
  "dependencies": { "@shawn/libnes": "=0.2.0" }
}
```

```text given libgfx/inc/gfx.inc
; libgfx
```

```json given project/.pak.json
{ "pak": 1, "allowConflicts": ["@shawn/libnes"] }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @shawn/libnes 0.2.1, 2 files, [..] bytes
sha256:[..]
$ cd ../libgfx
$ pak it
packed libgfx.pak: @shawn/libgfx 0.1.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak ../libgfx/libgfx.pak
warning: libgfx was built for @shawn/libnes 0.2.0, using 0.2.1
added libnes: @shawn/libnes 0.2.1 (../libnes/libnes.pak)
added libgfx: @shawn/libgfx 0.1.0 (../libgfx/libgfx.pak)
$ pak check
warning: libgfx was built for @shawn/libnes 0.2.0, using 0.2.1
```
