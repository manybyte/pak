# Pack leaves out what never ships

The author lists things that must never ship, by accident. pak packs the rest, and `--list`
shows only what went in.

Credential files are `.env` and `.env.*`, `.npmrc`, `.netrc`, `id_rsa`, `id_ed25519`, `*.pem`
and `*.key`.

```json given .pak.json
{
  "pak": 1,
  "name": "@shawn/demo",
  "version": "0.1.0",
  "files": ["include", ".projrc", ".paks"],
  "exclude": ["*.bak"]
}
```

```text given include/demo.h
/* demo */
```

```text given include/demo.h.bak
/* old demo */
```

```text given include/.env
TOKEN=secret
```

```text given .projrc
studio settings
```

```text given .paks/shawn/x/x.inc
; installed, not ours
```

```console
$ ln -s demo.h include/link.h
$ pak it
packed demo.pak: @shawn/demo 0.1.0, 2 files, [..] bytes
sha256:[..]
$ pak it --list
packed demo.pak: @shawn/demo 0.1.0, 2 files, [..] bytes
sha256:[..]
  .pak.json
  include/demo.h
```
