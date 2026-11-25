# A library pins exact versions

<!-- fixture: github-libnes -->

A library has a `name` and `version`, so it is built against one exact libnes. `pak install <pkg>`
writes `=0.2.1`. A library picks no profile; the project that uses it picks one. So it gets
libnes's shared files only, with no board's library or linker config.

```json given .pak.json
{ "pak": 1, "name": "@shawn/libgfx", "version": "0.1.0" }
```

```console
$ pak install github:manybyte/libnes
added libnes: @manybyte/libnes 0.2.1 (tag v0.2.1)
```

```json expect .pak.json
{
  "pak": 1,
  "name": "@shawn/libgfx",
  "version": "0.1.0",
  "dependencies": { "libnes": { "pak": "github:manybyte/libnes@=0.2.1" } }
}
```

```text tree .paks
.paks/.short/nes/sys.h
.paks/.short/nes/sys.inc
.paks/@manybyte/libnes
.paks/@manybyte/libnes@0.2.1/.pak.json
.paks/@manybyte/libnes@0.2.1/LICENSE
.paks/@manybyte/libnes@0.2.1/README.md
.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

```console
$ pak path --kind lib
```

A version typed in the command is written as typed, even in a library.

```console
$ pak remove libnes
removed libnes (@manybyte/libnes 0.2.1)
$ pak install github:manybyte/libnes@0.2
added libnes: @manybyte/libnes 0.2.1 (tag v0.2.1)
```

```json expect .pak.json
{
  "pak": 1,
  "name": "@shawn/libgfx",
  "version": "0.1.0",
  "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2" } }
}
```
