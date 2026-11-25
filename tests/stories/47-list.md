# List the installed dependency tree

<!-- fixture: github-libnes -->

Nothing installed is up to date. Listing uses the locked versions and installed manifests,
shows each shared package in full once, and leaves the project unchanged without GitHub.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak list
up to date
```

```text given github/manybyte/hud/refs
default main
main 8d8d8d8
v0.1.0 8d8d8d8
```

```json given github/manybyte/hud/8d8d8d8/.pak.json
{
  "pak": 1,
  "name": "@manybyte/hud",
  "version": "0.1.0",
  "description": "Score and lives display",
  "license": "MIT",
  "files": [],
  "dependencies": { "libnes": { "pak": "github:manybyte/libnes@0.2" } }
}
```

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "hud": { "pak": "github:manybyte/hud@0.1" },
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak list
up to date
$ pak install
installed @manybyte/hud 0.1.0
installed @manybyte/libnes 0.2.1, profile unrom
$ cp .pak.json manifest.before
$ cp pak.lock lock.before
$ mv github github-hidden
$ pak list
listed hud: @manybyte/hud 0.1.0 (github:manybyte/hud#8d8d8d8)
  listed libnes: @manybyte/libnes 0.2.1 (github:manybyte/libnes#3c4d5e6), profile unrom
listed libnes: @manybyte/libnes 0.2.1 (already listed)
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
$ pak list --all
error: pak list has no option --all
resolve: pak list
[exit 1]
$ mv .paks/@manybyte/libnes@0.2.1 .paks/libnes-hidden
$ pak list
error: @manybyte/libnes 0.2.1 isn't installed
resolve: pak install
[exit 1]
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
```

Unknown fields in installed manifests still warn when the tree or its requirement chains are read.

```console
$ mv .paks/libnes-hidden .paks/@manybyte/libnes@0.2.1
$ chmod u+w .paks/@manybyte/hud@0.1.0/.pak.json
```

```json given .paks/@manybyte/hud@0.1.0/.pak.json
{"pak":1,"name":"@manybyte/hud","version":"0.1.0","files":[],"futureField":true,"dependencies":{"libnes":{"pak":"github:manybyte/libnes@0.2"}}}
```

```console
$ cp .paks/@manybyte/hud@0.1.0/.pak.json hud.before
$ pak list
warning: @manybyte/hud 0.1.0: pak doesn't know "futureField"; check its spelling
listed hud: @manybyte/hud 0.1.0 (github:manybyte/hud#8d8d8d8)
  listed libnes: @manybyte/libnes 0.2.1 (github:manybyte/libnes#3c4d5e6), profile unrom
listed libnes: @manybyte/libnes 0.2.1 (already listed)
$ pak why @manybyte/libnes
warning: @manybyte/hud 0.1.0: pak doesn't know "futureField"; check its spelling
required this project → hud wants github:manybyte/hud@0.1 → @manybyte/hud 0.1.0 → libnes wants github:manybyte/libnes@0.2 → @manybyte/libnes 0.2.1
required this project → libnes wants github:manybyte/libnes@0.2 → @manybyte/libnes 0.2.1
$ cmp .paks/@manybyte/hud@0.1.0/.pak.json hud.before
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
```
