# Verify a local install

<!-- fixture: libnes-project in libnes -->

Verification uses the installed profile's checksum in `pak.lock`. A changed, added or
removed file, or a missing folder, names the package. Installing again restores a deleted folder.

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd libnes
$ pak it
packed libnes.pak: @manybyte/libnes 0.2.1, 10 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../libnes/libnes.pak --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (../libnes/libnes.pak)
```

```json expect project/pak.lock
{
  "lockVersion": 1,
  "packages": {
    "@manybyte/libnes@0.2.1": { "source": "file:../libnes/libnes.pak", "cksum": "sha256:[..]", "installed": "sha256:[..]" }
  },
  "aliases": { "libnes": "@manybyte/libnes@0.2.1" }
}
```

```console
$ pak verify
verified @manybyte/libnes 0.2.1
$ chmod u+w .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
$ printf '; patched\n' >> .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
$ pak verify
error: .paks/@manybyte/libnes@0.2.1 is damaged
resolve: delete .paks/@manybyte/libnes@0.2.1 and run pak install
[exit 1]
$ rm -rf .paks/@manybyte/libnes@0.2.1
$ pak install
installed @manybyte/libnes 0.2.1, profile unrom
$ pak verify
verified @manybyte/libnes 0.2.1
$ touch .paks/@manybyte/libnes@0.2.1/inc/extra.inc
$ pak verify
error: .paks/@manybyte/libnes@0.2.1 is damaged
resolve: delete .paks/@manybyte/libnes@0.2.1 and run pak install
[exit 1]
$ rm .paks/@manybyte/libnes@0.2.1/inc/extra.inc
$ rm .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
$ pak verify
error: .paks/@manybyte/libnes@0.2.1 is damaged
resolve: delete .paks/@manybyte/libnes@0.2.1 and run pak install
[exit 1]
$ rm -rf .paks/@manybyte/libnes@0.2.1
$ pak install
installed @manybyte/libnes 0.2.1, profile unrom
$ pak verify
verified @manybyte/libnes 0.2.1
$ rm -rf .paks/@manybyte/libnes@0.2.1
$ pak verify
error: .paks/@manybyte/libnes@0.2.1 is damaged
resolve: delete .paks/@manybyte/libnes@0.2.1 and run pak install
[exit 1]
```
