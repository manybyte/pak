# Two versions need "use"

<!-- fixture: github-libnes -->

The project is moving from libnes 0.1 to 0.2 and lists both under two names. Each version
installs into its own folder, but a build links only one, so the project lists the one it uses
in `"use"`. pak won't guess.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes@0.1": { "pak": "github:manybyte/libnes@0.1", "profile": "unrom" },
    "libnes@0.2": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak install
error: libnes@0.1 and libnes@0.2 are both @manybyte/libnes, and a build can use only one libnes
resolve: list one of them in "use"
[exit 1]
$ test -e .paks
[exit 1]
```

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes@0.1": { "pak": "github:manybyte/libnes@0.1", "profile": "unrom" },
    "libnes@0.2": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  },
  "use": ["libnes@0.2"]
}
```

```console
$ pak install
installed @manybyte/libnes 0.1.4, profile unrom (as libnes@0.1)
installed @manybyte/libnes 0.2.1, profile unrom (as libnes@0.2)
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.2.1 sys
```

Both versions sit side by side. The link `.paks/@manybyte/libnes` goes to the one `"use"` picks.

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
.paks/@manybyte/libnes@0.2.1/.pak.json
.paks/@manybyte/libnes@0.2.1/LICENSE
.paks/@manybyte/libnes@0.2.1/README.md
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

Switching is one edit to `"use"` and an install, which moves the link and installs nothing new.
The includes stay the same.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes@0.1": { "pak": "github:manybyte/libnes@0.1", "profile": "unrom" },
    "libnes@0.2": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  },
  "use": ["libnes@0.1"]
}
```

```console
$ pak install
switched to @manybyte/libnes 0.1.4 (as libnes@0.1)
$ cat .paks/@manybyte/libnes/nes/sys.inc
; libnes 0.1.4 sys
$ pak path --kind lib
.paks/@manybyte/libnes@0.1.4/build/lib/libnes-unrom.lib
```
