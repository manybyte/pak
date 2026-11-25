# Hostile archives

Two repos commit archives `pak it` would never build. Each install stops before writing
anything. Only the case collision can be accepted with `--allow-fsnames`.

```text given github/evil/escape/refs
default main
main 1111111
v1.0.0 1111111
```

```json given github/evil/escape/1111111/.pak.json
{ "pak": 1, "name": "@evil/escape", "version": "1.0.0" }
```

```text given-zip github/evil/escape/1111111/escape.pak
.pak.json => { "pak": 1, "name": "@evil/escape", "version": "1.0.0" }
../../../../outside.txt => boom
```

```text given github/evil/case/refs
default main
main 3333333
v1.0.0 3333333
```

```json given github/evil/case/3333333/.pak.json
{ "pak": 1, "name": "@evil/case", "version": "1.0.0" }
```

```text given-zip github/evil/case/3333333/case.pak
.pak.json => { "pak": 1, "name": "@evil/case", "version": "1.0.0" }
include/sys.inc => ; one
include/SYS.inc => ; two
```

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:evil/escape
error: github:evil/escape#v1.0.0 is damaged or unsafe
resolve: get a fresh copy of github:evil/escape#v1.0.0
[exit 1]
$ pak install github:evil/case
error: github:evil/case#v1.0.0 has names some file systems refuse
resolve: pak install github:evil/case#v1.0.0 --allow-fsnames
[exit 1]
$ test -e outside.txt
[exit 1]
$ test -e .paks/evil
[exit 1]
```

```json expect .pak.json
{ "pak": 1 }
```

```console
$ pak install github:evil/escape --allow-fsnames
error: github:evil/escape#v1.0.0 is damaged or unsafe
resolve: get a fresh copy of github:evil/escape#v1.0.0
[exit 1]
$ pak install github:evil/case --allow-fsnames
warning: github:evil/case tag v1.0.0: include/SYS.inc and include/sys.inc would be one file on macOS or Windows
warning: two files have SYS.inc: include "@evil/case/SYS.inc" or "@evil/case/sys.inc" instead
added case: @evil/case 1.0.0 (tag v1.0.0)
```
