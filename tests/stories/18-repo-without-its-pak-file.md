# Repo without its pak file

<!-- no-pack -->

The repo is called `nes-tools` but the package inside is `@manybyte/tools`, and the author never
committed the archive. pak looks for the file the package name gives, `tools.pak`, and says so.

```text given github/manybyte/nes-tools/refs
default main
main 8c9d0e1
v1.0.0 8c9d0e1
```

```json given github/manybyte/nes-tools/8c9d0e1/.pak.json
{
  "pak": 1,
  "name": "@manybyte/tools",
  "version": "1.0.0",
  "description": "NES build tools",
  "license": "MIT",
  "files": ["include"]
}
```

```text given github/manybyte/nes-tools/8c9d0e1/include/tools.h
/* tools */
```

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/nes-tools
error: github:manybyte/nes-tools has no tools.pak at tag v1.0.0
resolve: its author builds tools.pak with pak it and commits it at the repo root
[exit 1]
```
