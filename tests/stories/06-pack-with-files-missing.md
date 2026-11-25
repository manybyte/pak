# Pack with files missing

<!-- fixture: libnes-project -->

The mmc1 library wasn't built and the README was deleted. pak names both at once, with where
each is listed, and writes no archive.

```console
$ rm build/lib/libnes-mmc1.lib README.md
$ pak it
error: 2 listed files are missing:
  README.md (in "files")
  build/lib/libnes-mmc1.lib (in profile mmc1)
resolve: build them first, or add a "prepack" script that does
[exit 1]
$ test -e libnes.pak
[exit 1]
```
