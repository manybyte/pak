# Remove

<!-- fixture: github-libnes -->

Removing a dependency takes it out of `.pak.json`, `pak.lock` and `.paks/`.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (tag v0.2.1)
$ pak remove libnes
removed libnes (@manybyte/libnes 0.2.1)
```

```json expect .pak.json
{ "pak": 1, "dependencies": {} }
```

```json expect pak.lock
{ "lockVersion": 1, "packages": {}, "aliases": {} }
```

```text tree .paks
```

Removing it again names what the project does have.

```console
$ pak remove libnes
error: libnes is not a dependency of this project
[exit 1]
```
