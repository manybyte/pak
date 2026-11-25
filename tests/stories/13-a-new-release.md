# A new release

<!-- fixture: github-libnes -->

The project adds libnes while v0.2.0 is the newest tag.

```text given github/manybyte/libnes/refs
default main
main 2b3c4d5
v0.1.4 1a2b3c4
v0.2.0 2b3c4d5
```

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.0, profile unrom (tag v0.2.0)
```

Then libnes tags v0.2.1.

```text given github/manybyte/libnes/refs
default main
main 3c4d5e6
v0.1.4 1a2b3c4
v0.2.0 2b3c4d5
v0.2.1 3c4d5e6
```

A teammate clones the project and installs. They get exactly what `pak.lock` pins, not the new
release.

```console
$ rm -rf .paks
$ pak install
installed @manybyte/libnes 0.2.0, profile unrom
```

`pak outdated` shows the release; `pak update` takes it. The range in `.pak.json` already
accepts it, so only `pak.lock` changes.

```console
$ pak outdated
outdated @manybyte/libnes: current 0.2.0, wanted 0.2.1, latest 0.2.1
$ pak update
updated @manybyte/libnes 0.2.0 → 0.2.1
$ pak outdated
up to date
```

```json expect .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" } } }
```

```json expect pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "github:manybyte/libnes", "cksum": "sha256:[..]", "installed": "sha256:[..]", "rev": "3c4d5e6" }
  },
  "aliases": { "libnes": "@manybyte/libnes@0.2.1" }
}
```

The new version's folder replaces the old one's, and the link moves to it.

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
