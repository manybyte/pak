# Hand-edited package

<!-- fixture: github-libnes -->

Installed files are read-only, so an editor doesn't save over them by accident. Someone who makes
one writable and "fixes" it gets past that; `pak verify` names the package. Deleting its folder
and installing again puts the original back.

```json given .pak.json
{ "pak": 1 }
```

```console
$ pak install github:manybyte/libnes --profile unrom
added libnes: @manybyte/libnes 0.2.1, profile unrom (tag v0.2.1)
$ test -w .paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
[exit 1]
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
```
