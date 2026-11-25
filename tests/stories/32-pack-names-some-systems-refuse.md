# Pack names some systems refuse

A project built on Linux has `Sys.h` beside `sys.h`, and a `nul.h`. Both work there, but macOS
reads the first two as one file and Windows can't create `nul.h`. pak refuses them until the
author keeps them on purpose.

```json given .pak.json
{
  "pak": 1,
  "name": "@shawn/fx",
  "version": "0.1.0",
  "files": [{ "path": "upper/sys.h", "to": "include/Sys.h" }, "include"]
}
```

```text given upper/sys.h
upper
```

```text given include/sys.h
lower
```

```text given include/nul.h
null
```

```console
$ pak it
error: include/Sys.h and include/sys.h would be one file on macOS or Windows
error: include/nul.h uses a name Windows keeps for a device
resolve: rename each, or run pak it --allow-fsnames to keep them for systems where they work
[exit 1]
$ test -e fx.pak
[exit 1]
```

`--allow-fsnames` packs them, with a warning for each.

```console
$ pak it --allow-fsnames
warning: include/Sys.h and include/sys.h would be one file on macOS or Windows
warning: include/nul.h uses a name Windows keeps for a device
packed fx.pak: @shawn/fx 0.1.0, 4 files, [..] bytes
sha256:[..]
```
