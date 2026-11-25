# Find a local asset package's folder

An asset package needs no license to pack locally and no headers or profiles to install.
The folder query names its versioned install folder, using its full name or dependency alias.

```json given audio/.pak.json
{
  "pak": 1,
  "name": "@manybyte/audio-demo",
  "version": "0.1.0",
  "files": ["audio"],
  "kinds": { "song": [".track"] }
}
```

```text given audio/audio/songs/boss.track
boss song
```

```json given project/.pak.json
{ "pak": 1 }
```

```console
$ cd audio
$ pak it
packed audio-demo.pak: @manybyte/audio-demo 0.1.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../audio/audio-demo.pak
added audio-demo: @manybyte/audio-demo 0.1.0 (../audio/audio-demo.pak)
$ pak path @manybyte/audio-demo
.paks/@manybyte/audio-demo@0.1.0
$ test -d "$(pak path @manybyte/audio-demo)"
$ pak path audio-demo
.paks/@manybyte/audio-demo@0.1.0
$ pak path @manybyte/nothing
error: @manybyte/nothing isn't installed
[exit 1]
$ rm -r .paks/@manybyte/audio-demo@0.1.0
$ pak path @manybyte/audio-demo
error: @manybyte/audio-demo isn't installed
resolve: pak install
[exit 1]
```
