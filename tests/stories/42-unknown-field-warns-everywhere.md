# An unknown field warns wherever .pak.json is read

A later pak may add fields to `.pak.json`. This pak doesn't know them, so every command that
reads the file warns, naming the field, and goes on. A newer format version is refused.

```json given .pak.json
{ "pak": 1, "futureField": true }
```

```console
$ pak install
warning: .pak.json: pak doesn't know "futureField"; check its spelling
up to date
$ pak path --kind include
warning: .pak.json: pak doesn't know "futureField"; check its spelling
.paks/.short
.paks
$ pak check
warning: .pak.json: pak doesn't know "futureField"; check its spelling
$ pak verify
warning: .pak.json: pak doesn't know "futureField"; check its spelling
```

```json given .pak.json
{ "pak": 2 }
```

```console
$ pak install
error: .pak.json: the file needs a newer pak
resolve: update pak
[exit 1]
```

Adding a package reads the project manifest once, so its unknown field warns exactly once.

```json given .pak.json
{ "pak": 1, "futureField": true }
```

```text given-zip once.pak
.pak.json => {"pak":1,"name":"@acme/once","version":"1.0.0","files":[]}
```

```console
$ pak install ./once.pak
warning: .pak.json: pak doesn't know "futureField"; check its spelling
added once: @acme/once 1.0.0 (./once.pak)
```
