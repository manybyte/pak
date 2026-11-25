# Check two versions reached by one build

Both versions come from local archives. Merely leaving the other version installed is fine;
pointing the owner link at it while a later header root reaches the newer version is an error.

```json given old/.pak.json
{ "pak": 1, "name": "@shawn/libnes", "version": "0.1.4", "files": ["inc"] }
```

```text given old/inc/nes/sys.inc
; old sys
```

```json given new/.pak.json
{ "pak": 1, "name": "@shawn/libnes", "version": "0.2.0", "files": ["inc", "include"] }
```

```text given new/inc/nes/sys.inc
; new sys
```

```text given new/include/nes/sys.h
/* new sys */
```

```json given previous/.pak.json
{ "pak": 1 }
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd old
$ pak it
packed libnes.pak: @shawn/libnes 0.1.4, 2 files, [..] bytes
sha256:[..]
$ cd ../new
$ pak it
packed libnes.pak: @shawn/libnes 0.2.0, 3 files, [..] bytes
sha256:[..]
$ cd ../previous
$ pak install ../old/libnes.pak
added libnes: @shawn/libnes 0.1.4 (../old/libnes.pak)
$ cd ../project
$ pak install ../new/libnes.pak
added libnes: @shawn/libnes 0.2.0 (../new/libnes.pak)
$ cp -R ../previous/.paks/@shawn/libnes@0.1.4 .paks/@shawn/libnes@0.1.4
```

The aliases preserve the dependency keys for the two candidates in the diagnostic.

```json given project/pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@shawn/libnes@0.1.4": { "source": "file:../old/libnes.pak", "cksum": "sha256:0000000000000000000000000000000000000000000000000000000000000000" },
    "@shawn/libnes@0.2.0": { "source": "file:../new/libnes.pak", "cksum": "sha256:0000000000000000000000000000000000000000000000000000000000000000" }
  },
  "aliases": { "libnes@0.1": "@shawn/libnes@0.1.4", "libnes@0.2": "@shawn/libnes@0.2.0" }
}
```

```console
$ pak check
$ rm .paks/@shawn/libnes
$ ln -s libnes@0.1.4/inc .paks/@shawn/libnes
$ pak check
error: @shawn/libnes linked twice
    .paks/@shawn/libnes@0.1.4  (libnes@0.1)
    .paks/@shawn/libnes@0.2.0  (libnes@0.2)
resolve: list one of them in "use"
[exit 1]
$ rm .paks/@shawn/libnes
$ ln -s libnes@0.2.0/inc .paks/@shawn/libnes
$ pak check
```

A package link that points at nothing is damaged.

```console
$ rm .paks/@shawn/libnes
$ ln -s nothing/inc .paks/@shawn/libnes
$ pak check
error: .paks/@shawn/libnes is damaged
resolve: pak install
[exit 1]
```
