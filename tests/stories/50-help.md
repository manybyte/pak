# Ask pak for help

`pak help`, `pak --help` and `pak -h` list every command; naming a command shows what it takes.
Help needs no project and writes nothing.

```console
$ pak --help
pak installs and packs packages for retro C and assembly projects.

usage: pak <command> [options]
...
pak help <command> shows what a command takes.
$ pak -h
pak installs and packs packages for retro C and assembly projects.
...
$ pak help
pak installs and packs packages for retro C and assembly projects.
...
$ pak help install
usage: pak install [<pkg>...] [options]
...
  --profile <profile>       pick the profile of each named package that has profiles
$ pak it --help
usage: pak it [options]
...
$ ls -A | grep -v '^\.home$'
[exit 1]
```

```console
$ pak help publish
error: pak publish isn't a command
resolve: [..]
[exit 1]
```
