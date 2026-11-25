# Find one local package's files by kind

Kind queries use the package's declared endings and the project's glossary. A package query
returns only that package's files, even when another installed package has the same kind.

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

```text given audio/audio/songs/playsong.track
play song
```

```json given other/.pak.json
{
  "pak": 1,
  "name": "@someone/other",
  "version": "0.2.0",
  "files": ["other.track"],
  "kinds": { "song": [".track"] }
}
```

```text given other/other.track
another song
```

```json given project/.pak.json
{ "pak": 1, "glossary": { "music": ["song"] } }
```

```console
$ cd audio
$ pak it
packed audio-demo.pak: @manybyte/audio-demo 0.1.0, 3 files, [..] bytes
sha256:[..]
$ cd ../other
$ pak it
packed other.pak: @someone/other 0.2.0, 2 files, [..] bytes
sha256:[..]
$ cd ../project
$ pak install ../audio/audio-demo.pak ../other/other.pak
added audio-demo: @manybyte/audio-demo 0.1.0 (../audio/audio-demo.pak)
added other: @someone/other 0.2.0 (../other/other.pak)
$ pak path --kind song
.paks/@manybyte/audio-demo@0.1.0/audio/songs/boss.track
.paks/@manybyte/audio-demo@0.1.0/audio/songs/playsong.track
.paks/@someone/other@0.2.0/other.track
$ pak path @manybyte/audio-demo --kind song
.paks/@manybyte/audio-demo@0.1.0/audio/songs/boss.track
.paks/@manybyte/audio-demo@0.1.0/audio/songs/playsong.track
$ pak path audio-demo --kind music
.paks/@manybyte/audio-demo@0.1.0/audio/songs/boss.track
.paks/@manybyte/audio-demo@0.1.0/audio/songs/playsong.track
$ for path in $(pak path @manybyte/audio-demo --kind song); do test -f "$path" || exit 1; done
$ pak path @someone/other --kind song
.paks/@someone/other@0.2.0/other.track
$ pak path @manybyte/audio-demo --kind sfx
$ pak path @manybyte/nothing --kind song
error: @manybyte/nothing isn't installed
[exit 1]
```
