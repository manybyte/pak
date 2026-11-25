# Install starts a project

<!-- fixture: libnes-project in libnes -->

A folder with no `.pak.json` yet. `pak install` with nothing named has nothing to install, so it
says to start the project. Naming a package starts the project first, as `pak init` would, then
adds the package.

```text given project/.gitignore
build/
```

```console
$ cd project
$ pak install
error: there's no .pak.json
resolve: pak init
[exit 1]
$ test -e .pak.json
[exit 1]
$ pak install ../missing --profile unrom
wrote .pak.json
added .paks/ to .gitignore
error: there's no ../missing
[exit 1]
$ pak install ../libnes --profile unrom
added @manybyte/libnes 0.2.1, profile unrom (../libnes)
```

```json expect project/.pak.json
{
  "pak": 1,
  "files": ["include", "inc", "lib", "src", "assets", "docs", "README.md", "LICENSE"],
  "dependencies": {
    "@manybyte/libnes": { "path": "../libnes", "profile": "unrom" }
  }
}
```

```text expect project/.gitignore
build/
.paks/
```

```json expect project/pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "path:../libnes", "cksum": "sha256:[..]" }
  },
  "aliases": {}
}
```
