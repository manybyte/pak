# Typos and missing versions

<!-- fixture: github-libnes -->

Each mistake fails on its own terms, says what exists instead, and writes nothing. pak never
falls back to something close.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes@0.5 --profile unrom
error: libnes has no version 0.5
  It has 0.1.4, 0.2.0 and 0.2.1.
resolve: pak install github:manybyte/libnes@0.2
[exit 1]
$ pak install github:manybyte/libnse --profile unrom
error: github:manybyte/libnse not found
[exit 1]
$ pak install github:manybyte/libnes --profile unorm
error: libnes has no profile unorm; its profiles are nrom, unrom and mmc1
[exit 1]
$ pak install github:manybyte/libnes#v9.9.9 --profile unrom
error: github:manybyte/libnes has no v9.9.9
resolve: pak info github:manybyte/libnes
[exit 1]
$ test -e .paks
[exit 1]
```

```json expect .pak.json
{ "pak": 1 }
```
