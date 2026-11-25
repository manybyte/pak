# Init a project

A project folder already has a `.gitignore`. `pak init` writes a `.pak.json` that installs as is,
with the standard layout in `files`, and adds `.paks/` to the existing `.gitignore`, keeping
what was there.

```text given .gitignore
build/
```

```console
$ pak init
wrote .pak.json
added .paks/ to .gitignore
```

```json expect .pak.json
{
  "pak": 1,
  "files": ["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"]
}
```

```text expect .gitignore
build/
.paks/
```

The project can install straight away: there is nothing to install yet.

```console
$ pak install
up to date
```
