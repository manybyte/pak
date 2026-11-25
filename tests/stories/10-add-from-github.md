# Add from GitHub

<!-- fixture: github-libnes -->

libnes on GitHub has tags v0.1.4, v0.2.0 and v0.2.1. A project adds it with no version and picks
the unrom board. pak takes the newest tag, writes a range that accepts later 0.2 fixes, pins
the exact commit in `pak.lock`, and installs only the unrom board's files, in a folder named by
the version. The link `.paks/@manybyte/libnes` goes to its header folder, so includes never name
the version.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (tag v0.2.1)
```

```json expect .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  }
}
```

```json expect pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "github:manybyte/libnes", "cksum": "sha256:[..]", "installed": "sha256:[..]", "rev": "3c4d5e6" }
  },
  "aliases": {
    "libnes": "@manybyte/libnes@0.2.1"
  }
}
```

```text tree .paks
.paks/.short/nes/sys.h
.paks/.short/nes/sys.inc
.paks/@manybyte/libnes
.paks/@manybyte/libnes@0.2.1/.pak.json
.paks/@manybyte/libnes@0.2.1/LICENSE
.paks/@manybyte/libnes@0.2.1/README.md
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

Running install again has nothing to do.

```console
$ pak install
up to date
```
