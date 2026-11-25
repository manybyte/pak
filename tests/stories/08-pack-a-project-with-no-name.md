# Pack a project with no name

A project that is never shared has no `name` or `version`. Packing it needs both: the name names
the file, and the version names the folder it installs into.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak it
error: .pak.json needs "name" and "version"
resolve: add "name": "@you/[..]", "version": "0.1.0" to .pak.json
[exit 1]
```
