# Pack libnes

<!-- fixture: libnes-project -->

libnes lists `inc`, `include`, `README.md` and `LICENSE` for every build, and one library
and linker config per board. `src/` and `temp/` aren't listed, so they stay out without being
mentioned.

```console
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
```

`--list` shows exactly what consumers receive, every board's files included.

```console
$ cp libnes.pak first.pak
$ pak it --list
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
  .pak.json
  LICENSE
  README.md
  build/lib/libnes-mmc1.lib
  build/lib/libnes-nrom.lib
  build/lib/libnes-unrom.lib
  cfg/libnes-nrom.cfg
  cfg/libnes-unrom.cfg
  inc/nes/sys.inc
  include/nes/sys.h
```

Packing unchanged files again gives the same bytes, so the committed `libnes.pak` only shows
up in git when its contents really changed.

```console
$ cmp first.pak libnes.pak
```
