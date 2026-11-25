# Repo without version tags

Not every author tags versions. famistudio has only a `release-3` tag, which isn't a version.
pak follows the default branch, pins its commit, and names the install folder by that commit.
famistudio has no header folder, so it gets no link. Its author commits
`famistudio.pak` at each commit; the fixture packs it from the explicit `src` file list.

```text given github/manybyte/famistudio/refs
default main
main 5e6f7a8
release-3 5e6f7a8
```

```json given github/manybyte/famistudio/5e6f7a8/.pak.json
{
  "pak": 1,
  "name": "@manybyte/famistudio",
  "version": "4.4.1",
  "description": "FamiStudio sound engine, as source",
  "license": "MIT",
  "files": ["src"]
}
```

```text given github/manybyte/famistudio/5e6f7a8/src/famistudio.s
; famistudio 4.4.1
```

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/famistudio
added famistudio: @manybyte/famistudio 4.4.1 from main at 5e6f7a8 (the repo has no version tags)
```

```json expect .pak.json
{ "pak": 1, "dependencies": { "famistudio": { "pak": "github:manybyte/famistudio#main" } } }
```

```json expect pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/famistudio@5e6f7a8": { "source": "github:manybyte/famistudio", "rev": "5e6f7a8", "cksum": "sha256:[..]" }
  },
  "aliases": { "famistudio": "@manybyte/famistudio@5e6f7a8" }
}
```

```text tree .paks
.paks/@manybyte/famistudio@5e6f7a8/.pak.json
.paks/@manybyte/famistudio@5e6f7a8/src/famistudio.s
```

The author pushes a fix to main. Install keeps the pinned commit; update moves to the new one.

```json given github/manybyte/famistudio/6a7b8c9/.pak.json
{
  "pak": 1,
  "name": "@manybyte/famistudio",
  "version": "4.4.1",
  "description": "FamiStudio sound engine, as source",
  "license": "MIT",
  "files": ["src"]
}
```

```text given github/manybyte/famistudio/6a7b8c9/src/famistudio.s
; famistudio 4.4.1, with a fix
```

```text given github/manybyte/famistudio/refs
default main
main 6a7b8c9
release-3 5e6f7a8
```

```console
$ pak install
up to date
$ pak outdated
outdated @manybyte/famistudio: current 5e6f7a8, wanted 6a7b8c9, latest 6a7b8c9
$ pak update
updated @manybyte/famistudio 5e6f7a8 → 6a7b8c9 (main)
```

```text tree .paks
.paks/@manybyte/famistudio@6a7b8c9/.pak.json
.paks/@manybyte/famistudio@6a7b8c9/src/famistudio.s
```

Asking for a version from a repo with no version tags fails and says why.

```console
$ pak install github:manybyte/famistudio@4
error: github:manybyte/famistudio has no versions yet
resolve: pak info github:manybyte/famistudio
[exit 1]
```
