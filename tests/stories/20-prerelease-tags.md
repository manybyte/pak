# Prerelease tags

<!-- fixture: github-libnes -->

libnes tags a beta of 0.3.0. Nobody gets it unless they ask for it by name.

```text given github/manybyte/libnes/refs
default main
main 6f7a8b9
v0.1.4 1a2b3c4
v0.2.0 2b3c4d5
v0.2.1 3c4d5e6
v0.3.0-beta.1 6f7a8b9
```

```json given github/manybyte/libnes/6f7a8b9/.pak.json
{
  "pak": 1,
  "name": "@manybyte/libnes",
  "version": "0.3.0-beta.1",
  "description": "NES runtime for ca65 and cc65",
  "license": "MIT",
  "files": ["inc"],
  "profiles": { "unrom": ["cfg/libnes-unrom.cfg"] }
}
```

```text given github/manybyte/libnes/6f7a8b9/inc/nes/sys.inc
; libnes 0.3.0-beta.1 sys
```

```text given github/manybyte/libnes/6f7a8b9/cfg/libnes-unrom.cfg
# libnes 0.3.0-beta.1 unrom linker config
```

```json given .pak.json
{ "pak": 1 }
```

`0.3` doesn't match a prerelease, and the error points at it.

```console
$ pak install github:manybyte/libnes@0.3 --profile unrom
error: libnes 0.3 is only out as a test version, 0.3.0-beta.1
resolve: pak install github:manybyte/libnes@0.3.0-beta.1
[exit 1]
$ pak install github:manybyte/libnes@0.3.0-beta.1 --profile unrom
added libnes: @manybyte/libnes 0.3.0-beta.1, profile unrom (tag v0.3.0-beta.1)
```

Without a version, pak takes the newest release, not the beta.

```console
$ pak remove libnes
removed libnes (@manybyte/libnes 0.3.0-beta.1)
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (tag v0.2.1)
```
