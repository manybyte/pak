# CI with --locked

<!-- fixture: github-libnes -->

The project is on libnes 0.2.1.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (tag v0.2.1)
```

Someone changes the requirement to 0.1 by hand and pushes without running install. CI runs
`pak install --locked`, which refuses to resolve and fails instead.

```json given .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.1", "profile": "unrom" } } }
```

```console
$ pak install --locked
error: pak.lock is out of date: libnes wants github:manybyte/libnes@0.1, pak.lock has 0.2.1
resolve: pak install, then commit pak.lock
[exit 1]
```

On their machine, plain `pak install` resolves only libnes, the one requirement that changed.

```console
$ pak install
installed @manybyte/libnes 0.1.4, profile unrom (was 0.2.1)
$ pak install --locked
up to date
```

```text tree .paks
.paks/.short/nes/sys.h
.paks/.short/nes/sys.inc
.paks/@manybyte/libnes
.paks/@manybyte/libnes@0.1.4/.pak.json
.paks/@manybyte/libnes@0.1.4/LICENSE
.paks/@manybyte/libnes@0.1.4/README.md
.paks/@manybyte/libnes@0.1.4/build/lib/libnes-unrom.lib
.paks/@manybyte/libnes@0.1.4/cfg/libnes-unrom.cfg
.paks/@manybyte/libnes@0.1.4/inc/nes/sys.inc
.paks/@manybyte/libnes@0.1.4/include/nes/sys.h
```
