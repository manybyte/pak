# Pack two files one place

`to` moves an untidy build output to a tidy place, but `lib/` already has a file there. pak
won't pick one.

```json given .pak.json
{
  "pak": 1,
  "name": "@shawn/fx",
  "version": "0.1.0",
  "files": [{ "path": "build/out/fx.lib", "to": "lib/fx.lib" }, "lib"]
}
```

```text given build/out/fx.lib
new fx
```

```text given lib/fx.lib
old fx
```

```console
$ pak it
error: 2 files would land on lib/fx.lib:
  build/out/fx.lib (to lib/fx.lib)
  lib/fx.lib
[exit 1]
$ test -e fx.pak
[exit 1]
```
