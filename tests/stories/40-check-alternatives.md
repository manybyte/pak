# Check alternatives with no match

A warning names each unmatched sub-list in files and the selected profile. A fallback
always matches, and an unselected profile does not warn.

```json given library/.pak.json
{
  "pak": 1, "name": "@manybyte/alternatives", "version": "1.0.0",
  "files": [
    [{ "path": "lib/base.lib", "for": "cc65@2.19" }],
    [{ "path": "lib/fallback.lib" }]
  ],
  "profiles": {
    "chosen": [[{ "path": "lib/chosen.lib", "for": "retro65" }]],
    "other": [[{ "path": "lib/other.lib", "for": "other" }]]
  }
}
```

```text given library/lib/base.lib
base
```

```text given library/lib/fallback.lib
fallback
```

```text given library/lib/chosen.lib
chosen
```

```text given library/lib/other.lib
other
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd library
$ pak it
packed alternatives.pak: @manybyte/alternatives 1.0.0, 5 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../library/alternatives.pak --profile chosen
added alternatives: @manybyte/alternatives 1.0.0, profile chosen (../library/alternatives.pak)
$ pak check
warning: alternatives: no alternative in item 1 of "files" matches this project's compatibility
warning: alternatives: no alternative in item 1 of profile "chosen" matches this project's compatibility
```

```json given project/.pak.json
{
  "pak": 1,
  "compatibility": ["cc65@2.20", "retro65"],
  "dependencies": { "alternatives": { "pak": "file:../library/alternatives.pak", "profile": "chosen" } }
}
```

```console
$ pak install
installed @manybyte/alternatives 1.0.0, profile chosen
$ pak check
```
