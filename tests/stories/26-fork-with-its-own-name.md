# Fork with its own name

<!-- fixture: github-libnes -->
<!-- fixture: github-libnes-forks -->

shawn forked libnes to fix a bug and renamed it `@shawn/libnes` 0.2.2. The project lists both,
the original and the fork, to try the fix. Two owners' packages of one name are candidates for
one libnes, like two versions of it: each installs, a build links only one, and pak won't guess.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libnes-fix": { "pak": "github:shawn/libnes@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak install
error: libnes is @manybyte/libnes and libnes-fix is @shawn/libnes, and a build can use only one libnes
resolve: list one of them in "use"
[exit 1]
$ test -e .paks
[exit 1]
```

`"use"` picks the fork.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libnes-fix": { "pak": "github:shawn/libnes@0.2", "profile": "unrom" }
  },
  "use": ["libnes-fix"]
}
```

```console
$ pak install
installed @manybyte/libnes 0.2.1, profile unrom (as libnes)
installed @shawn/libnes 0.2.2, profile unrom (as libnes-fix)
$ cat .paks/@shawn/libnes/nes/sys.inc
; @shawn/libnes 0.2.2 sys
```

Each has its own folder, named by its owner and version, so nothing is overwritten. Only the fork,
the one the build uses, has a link.

```text tree .paks
.paks/.short/nes/sys.h
.paks/.short/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/.pak.json
.paks/@manybyte/libnes@0.2.1/LICENSE
.paks/@manybyte/libnes@0.2.1/README.md
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
.paks/@shawn/libnes
.paks/@shawn/libnes@0.2.2/.pak.json
.paks/@shawn/libnes@0.2.2/LICENSE
.paks/@shawn/libnes@0.2.2/README.md
.paks/@shawn/libnes@0.2.2/build/lib/libnes-unrom.lib
.paks/@shawn/libnes@0.2.2/cfg/libnes-unrom.cfg
.paks/@shawn/libnes@0.2.2/inc/nes/sys.inc
.paks/@shawn/libnes@0.2.2/include/nes/sys.h
```

Going back to the original is one edit to `"use"` and an install, which moves the link to
`.paks/@manybyte/libnes`.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libnes-fix": { "pak": "github:shawn/libnes@0.2", "profile": "unrom" }
  },
  "use": ["libnes"]
}
```

```console
$ pak install
switched to @manybyte/libnes 0.2.1 (as libnes)
$ pak path --kind lib
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
```
