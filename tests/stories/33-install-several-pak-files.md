# Install several pak files

<!-- fixture: libnes-project in libnes -->

`pak install` with packages named adds them all in one run. `--profile` goes to each one that
has profiles. If any of them can't be added, none is.

```json given project/.pak.json
{ "pak": 1 }
```

```json given libsnd/.pak.json
{
  "pak": 1,
  "name": "@manybyte/libsnd",
  "version": "0.1.0",
  "license": "MIT",
  "files": ["include"]
}
```

```text given libsnd/include/snd.h
/* libsnd */
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
$ cd ../libsnd
$ pak it
packed libsnd.pak: @manybyte/libsnd 0.1.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak ../libsnd/libsdn.pak --profile unrom
error: there's no ../libsnd/libsdn.pak
[exit 1]
$ pak install ../libnes/libnes.pak ../libsnd/libsnd.pak
error: libnes needs a profile: nrom, unrom, mmc1
resolve: pak install ../libnes/libnes.pak --profile <profile>
[exit 1]
$ test -e .paks
[exit 1]
$ test -e pak.lock
[exit 1]
```

```json expect project/.pak.json
{ "pak": 1 }
```

```console
$ pak install ../libnes/libnes.pak ../libsnd/libsnd.pak --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (../libnes/libnes.pak)
added libsnd: @manybyte/libsnd 0.1.0 (../libsnd/libsnd.pak)
$ pak install
up to date
```

```json expect project/.pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "file:../libnes/libnes.pak", "profile": "unrom" },
    "libsnd": { "pak": "file:../libsnd/libsnd.pak" }
  }
}
```

```json expect project/pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "file:../libnes/libnes.pak", "cksum": "sha256:[..]", "installed": "sha256:[..]" },
    "@manybyte/libsnd@0.1.0": { "source": "file:../libsnd/libsnd.pak", "cksum": "sha256:[..]" }
  },
  "aliases": { "libnes": "@manybyte/libnes@0.2.1", "libsnd": "@manybyte/libsnd@0.1.0" }
}
```
