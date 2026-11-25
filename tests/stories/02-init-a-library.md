# Init a library

A library is named when it is created. A bad name fails before anything is written, and says
what a good one looks like.

```console
$ pak init @Shawn/LibNES
error: @Shawn/LibNES isn't a package name; it should look like @shawn/libnes
[exit 1]
$ pak init libnes
error: libnes isn't a package name; it should look like @you/libnes
[exit 1]
$ test -e .pak.json
[exit 1]
```

```console
$ pak init @shawn/libnes
wrote .pak.json
added .paks/ to .gitignore
```

```json expect .pak.json
{
  "pak": 1,
  "name": "@shawn/libnes",
  "version": "0.1.0",
  "files": ["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"]
}
```

```text expect .gitignore
.paks/
```

Packing straight away stops: the standard folders are skipped until they exist, but the
README and license must be there.

```console
$ pak it
error: 2 listed files are missing:
  LICENSE (in "files")
  README.md (in "files")
resolve: build them first, or add a "prepack" script that does
[exit 1]
```

With those written and one header, the library packs. The folders it doesn't have yet are
left for later.

```console
$ mkdir -p include/nes && echo '/* sys */' > include/nes/sys.h
$ echo '# libnes' > README.md && echo 'MIT' > LICENSE
$ pak it
packed libnes.pak: @shawn/libnes 0.1.0, 4 files, [..] bytes
sha256:[..]
```
