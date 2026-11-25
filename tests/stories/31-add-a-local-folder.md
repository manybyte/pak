# Add a local folder

<!-- fixture: libnes-project in libnes -->

The project points at the libnes project folder itself, with no `pak it` first. pak copies the
files libnes ships into `.paks/`, the same place a release would go, and copies them again
when they change.

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd project
$ pak install ../libnes --profile unrom
added @manybyte/libnes 0.2.1, profile unrom (../libnes)
$ pak path --kind lib
.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
$ cp -R .paks/@manybyte/libnes@0.2.1 previous-libnes
```

```json expect project/.pak.json
{
  "pak": 1,
  "dependencies": {
    "@manybyte/libnes": { "path": "../libnes", "profile": "unrom" }
  }
}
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

```text tree project/.paks
project/.paks/.short/nes/sys.h
project/.paks/.short/nes/sys.inc
project/.paks/@manybyte/libnes
project/.paks/@manybyte/libnes@0.2.1/.pak.json
project/.paks/@manybyte/libnes@0.2.1/LICENSE
project/.paks/@manybyte/libnes@0.2.1/README.md
project/.paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
project/.paks/@manybyte/libnes@0.2.1/cfg/libnes-unrom.cfg
project/.paks/@manybyte/libnes@0.2.1/inc/nes/sys.inc
project/.paks/@manybyte/libnes@0.2.1/include/nes/sys.h
```

A rebuilt library reaches the project on its next install.

```text given libnes/build/lib/libnes-unrom.lib
rebuilt
```

```console
$ pak install
updated @manybyte/libnes 0.2.1: ../libnes changed
$ cat .paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
rebuilt
```

A teammate's lockfile can already record the rebuilt library while this machine still has the
old files under the same version. Installing repairs the folder and keeps the lockfile's time.

```console
$ rm -r .paks/@manybyte/libnes@0.2.1
$ mv previous-libnes .paks/@manybyte/libnes@0.2.1
$ cp pak.lock lock-before
$ touch -t 200001010000 pak.lock
$ pak install --locked
installed @manybyte/libnes 0.2.1, profile unrom
$ cat .paks/@manybyte/libnes@0.2.1/build/lib/libnes-unrom.lib
rebuilt
$ cmp pak.lock lock-before
$ test pak.lock -ot lock-before
```

A folder that isn't a package says so.

```console
$ pak install ../libnes/src
error: there's no ../libnes/src/.pak.json
resolve: point at the folder that holds the package's .pak.json
[exit 1]
```
