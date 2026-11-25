# Inspect a package without installing it

<!-- fixture: github-libnes -->
<!-- no-pack -->

GitHub inspection reads the selected manifest without needing a built `.pak`, running
scripts, selecting a profile or resolving its dependencies. Versions come from version
tags; tags and file declarations come from the manifest, including every profile.

```console
$ pak info github:manybyte/libnes
inspected @manybyte/libnes 0.2.1
versions: 0.1.4, 0.2.0, 0.2.1
tags: none
license: MIT
profiles: nrom, unrom, mmc1
files: inc, include, README.md, LICENSE
files (profile nrom): build/lib/libnes-nrom.lib, cfg/libnes-nrom.cfg
files (profile unrom): build/lib/libnes-unrom.lib, cfg/libnes-unrom.cfg
files (profile mmc1): build/lib/libnes-mmc1.lib
$ pak info github:manybyte/libnes@=0.2.0
inspected @manybyte/libnes 0.2.0
versions: 0.1.4, 0.2.0, 0.2.1
tags: none
license: MIT
profiles: nrom, unrom, mmc1
files: inc, include, README.md, LICENSE
files (profile nrom): build/lib/libnes-nrom.lib, cfg/libnes-nrom.cfg
files (profile unrom): build/lib/libnes-unrom.lib, cfg/libnes-unrom.cfg
files (profile mmc1): build/lib/libnes-mmc1.lib
$ pak info github:manybyte/libnes#main
inspected @manybyte/libnes 0.2.1
versions: 0.1.4, 0.2.0, 0.2.1
tags: none
license: MIT
profiles: nrom, unrom, mmc1
files: inc, include, README.md, LICENSE
files (profile nrom): build/lib/libnes-nrom.lib, cfg/libnes-nrom.cfg
files (profile unrom): build/lib/libnes-unrom.lib, cfg/libnes-unrom.cfg
files (profile mmc1): build/lib/libnes-mmc1.lib
$ test ! -e .pak.json && test ! -e pak.lock && test ! -e .paks
```

A folder can describe files that have not been built yet. Inspection never runs its script.

```json given folder/.pak.json
{"pak":1,"name":"@acme/local","version":"1.0.0","tags":["nes"],"license":"MIT","files":[],"profiles":{"debug":["unbuilt.lib"]},"scripts":{"prepack":"touch ran-script"}}
```

```text given-zip local.pak
.pak.json => {"pak":1,"name":"@acme/archive","version":"2.0.0","files":[]}
```

```console
$ cp folder/.pak.json folder.before
$ pak info ./folder
inspected @acme/local 1.0.0
versions: 1.0.0
tags: nes
license: MIT
profiles: debug
files: none
files (profile debug): unbuilt.lib
$ cmp folder/.pak.json folder.before
$ test ! -e folder/ran-script && test ! -e folder/local.pak && test ! -e .paks && test ! -e pak.lock
$ pak info ./local.pak
inspected @acme/archive 2.0.0
versions: 2.0.0
tags: none
license: not specified
profiles: none
files: none
```

Installed names and aliases use the installed manifest even after the original source is gone.

```json given .pak.json
{"pak":1}
```

```console
$ pak install ./local.pak
added archive: @acme/archive 2.0.0 (./local.pak)
$ cp .pak.json manifest.before
$ cp pak.lock lock.before
$ find .paks -type f -exec cksum {} \; | sort > installed.before
$ rm local.pak
$ pak info archive
inspected @acme/archive 2.0.0
versions: 2.0.0
tags: none
license: not specified
profiles: none
files: none
$ pak info @acme/archive
inspected @acme/archive 2.0.0
versions: 2.0.0
tags: none
license: not specified
profiles: none
files: none
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
$ find .paks -type f -exec cksum {} \; | sort > installed.after
$ cmp installed.before installed.after
$ pak info absent
error: absent isn't installed
resolve: pak install
[exit 1]
$ pak info ./missing.pak
error: there's no ./missing.pak
[exit 1]
$ pak info ./missing-folder
error: there's no ./missing-folder
[exit 1]
$ pak info github:manybyte/absent
error: github:manybyte/absent not found
[exit 1]
$ pak info github:manybyte/libnes#absent
error: github:manybyte/libnes has no absent
resolve: pak info github:manybyte/libnes
[exit 1]
$ pak info
error: pak info takes <pkg>
[exit 1]
$ pak info --all
error: pak info has no option --all
resolve: pak info takes <pkg>
[exit 1]
$ pak info archive extra
error: pak info has no option extra
resolve: pak info takes <pkg>
[exit 1]
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
```

Inspection reports unknown fields in the selected GitHub or installed manifest, and names a
damaged installed copy instead of pretending it is absent. Failed inspection preserves the file.

```text given github/acme/future/refs
default main
main abcdef0
v1.0.0 abcdef0
```

```json given github/acme/future/abcdef0/.pak.json
{"pak":1,"name":"@acme/future","version":"1.0.0","files":[],"futureField":true}
```

```console
$ pak info github:acme/future
warning: github:acme/future at abcdef0: .pak.json: pak doesn't know "futureField"; check its spelling
inspected @acme/future 1.0.0
versions: 1.0.0
tags: none
license: not specified
profiles: none
files: none
$ chmod u+w .paks/@acme/archive@2.0.0/.pak.json
```

```json given .paks/@acme/archive@2.0.0/.pak.json
{"pak":1,"name":"@acme/archive","version":"2.0.0","files":[],"futureField":true}
```

```console
$ cp .paks/@acme/archive@2.0.0/.pak.json archive.before
$ pak info archive
warning: @acme/archive 2.0.0: pak doesn't know "futureField"; check its spelling
inspected @acme/archive 2.0.0
versions: 2.0.0
tags: none
license: not specified
profiles: none
files: none
$ cmp .paks/@acme/archive@2.0.0/.pak.json archive.before
$ printf '{' > .paks/@acme/archive@2.0.0/.pak.json
$ cp .paks/@acme/archive@2.0.0/.pak.json damaged.before
$ pak info archive
error: .paks/@acme/archive@2.0.0 is damaged
resolve: delete .paks/@acme/archive@2.0.0 and run pak install
[exit 1]
$ cmp .paks/@acme/archive@2.0.0/.pak.json damaged.before
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
```

Archive inspection reports manifest warnings without changing the archive or project.

```text given-zip future.pak
.pak.json => {"pak":1,"name":"@acme/future","version":"1.0.0","files":[],"futureField":true}
```

```console
$ cp future.pak future.before
$ pak info ./future.pak
warning: ./future.pak: pak doesn't know "futureField"; check its spelling
inspected @acme/future 1.0.0
versions: 1.0.0
tags: none
license: not specified
profiles: none
files: none
$ cmp future.pak future.before
$ cmp .pak.json manifest.before
$ cmp pak.lock lock.before
```
