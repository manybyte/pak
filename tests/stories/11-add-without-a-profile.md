# Add without a profile

<!-- fixture: github-libnes -->

libnes has profiles, and a project must pick one. Here there is no terminal to ask in, as in
Studio, so `pak install <pkg>` fails, lists the choices and writes nothing.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes
error: libnes needs a profile: nrom, unrom, mmc1
resolve: pak install github:manybyte/libnes --profile <profile>
[exit 1]
$ test -e .paks
[exit 1]
```

```json expect .pak.json
{ "pak": 1 }
```

The same pick missing from a hand-written `.pak.json` stops `pak install` the same way.

```json given .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2" } } }
```

```console
$ pak install
error: libnes needs a profile: nrom, unrom, mmc1
resolve: add "profile" to libnes in .pak.json
[exit 1]
```
