# Tag holds another version

The author tagged v1.2.0 but forgot to bump `.pak.json`, which says 1.3.0. pak won't guess
which one is right.

```text given github/manybyte/libsnd/refs
default main
main 7b8c9d0
v1.2.0 7b8c9d0
```

```json given github/manybyte/libsnd/7b8c9d0/.pak.json
{
  "pak": 1,
  "name": "@manybyte/libsnd",
  "version": "1.3.0",
  "description": "NES sound driver",
  "license": "MIT",
  "files": ["include"]
}
```

```text given github/manybyte/libsnd/7b8c9d0/include/snd.h
/* libsnd */
```

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libsnd@1.2
error: libsnd tag v1.2.0 holds version 1.3.0
resolve: the repo's tag and its .pak.json version must match; tell its author
[exit 1]
$ test -e .paks
[exit 1]
```

```json expect .pak.json
{ "pak": 1 }
```
