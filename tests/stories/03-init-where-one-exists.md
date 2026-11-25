# Init where one exists

Running `pak init` in a project that already has a `.pak.json` changes nothing. It never
overwrites a manifest, and never adds a second `.paks/` line.

```json given .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" } } }
```

```text given .gitignore
.paks/
```

```console
$ pak init
error: .pak.json already exists
[exit 1]
$ pak init @shawn/myproject
error: .pak.json already exists
[exit 1]
```

```json expect .pak.json
{ "pak": 1, "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" } } }
```

```text expect .gitignore
.paks/
```
