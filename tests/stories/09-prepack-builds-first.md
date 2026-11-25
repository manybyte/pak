# Prepack builds first

`prepack` runs before pak looks for files, so it can build the library being packed. It runs
only once the author approves it; a story has no terminal to ask in, so it approves with
`--allow-scripts`. Its output shows as it runs. When it fails, nothing is packed.

```json given .pak.json
{
  "pak": 1,
  "name": "@shawn/fx",
  "version": "0.1.0",
  "files": ["lib"],
  "scripts": { "prepack": "sh build.sh" }
}
```

```text given build.sh
echo building fx
mkdir -p lib
exit 2
```

Without approval, the script doesn't run and nothing is packed.

```console
$ pak it
error: prepack needs your approval to run: sh build.sh
resolve: run pak it in a terminal to be asked, or pak it --allow-scripts
[exit 1]
$ test -e lib
[exit 1]
$ pak it --allow-scripts
building fx
error: prepack failed (exit 2): sh build.sh
[exit 1]
$ test -e fx.pak
[exit 1]
```

The build is fixed and makes `lib/fx.lib`.

```text given build.sh
echo building fx
mkdir -p lib
echo fx > lib/fx.lib
```

```console
$ pak it --allow-scripts
building fx
packed fx.pak: @shawn/fx 0.1.0, 2 files, [..] bytes
sha256:[..]
```

A build can't pass approval along to the pak commands it runs. Here the build also packs a helper
package with a `prepack` of its own, and passes `--allow-scripts` itself.

```json given helper/.pak.json
{
  "pak": 1,
  "name": "@shawn/helper",
  "version": "0.1.0",
  "scripts": { "prepack": "echo building helper" }
}
```

```text given build.sh
echo building fx
cd helper && pak it --allow-scripts
```

```console
$ pak it --allow-scripts
building fx
error: --allow-scripts came from prepack, a script pak ran; only you can approve a script
resolve: pack helper yourself first, or run the outer pak it in a terminal
error: prepack failed (exit 1): sh build.sh
[exit 1]
$ test -e helper/helper.pak
[exit 1]
```
