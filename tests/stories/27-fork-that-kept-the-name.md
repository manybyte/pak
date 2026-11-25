# Fork that kept the name

<!-- fixture: github-libnes -->
<!-- fixture: github-libnes-forks -->

shawn's `libnes-fix` repo never changed its `.pak.json`: it still says `@manybyte/libnes` 0.2.1,
the same name and version as the original. Both would install into the same folder, so pak
refuses to install either and says how to fix it.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes": { "pak": "github:manybyte/libnes@0.2", "profile": "unrom" },
    "libnes-fix": { "pak": "github:shawn/libnes-fix@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak install
error: two sources hold @manybyte/libnes 0.2.1:
  libnes      github:manybyte/libnes tag v0.2.1
  libnes-fix  github:shawn/libnes-fix tag v0.2.1
resolve: the fork needs its own name in its .pak.json, such as @shawn/libnes; or keep only one of them
[exit 1]
$ test -e .paks
[exit 1]
```

Using only the fork works, but the package claims an owner the repo doesn't have, so pak says
where it really came from.

```json given .pak.json
{
  "pak": 1,
  "dependencies": {
    "libnes-fix": { "pak": "github:shawn/libnes-fix@0.2", "profile": "unrom" }
  }
}
```

```console
$ pak install
warning: github:shawn/libnes-fix calls itself @manybyte/libnes, but the repo belongs to shawn
installed @manybyte/libnes 0.2.1, profile unrom
```

```json expect pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "github:shawn/libnes-fix", "cksum": "sha256:[..]", "installed": "sha256:[..]", "rev": "9b9b9b9" }
  },
  "aliases": { "libnes-fix": "@manybyte/libnes@0.2.1" }
}
```
