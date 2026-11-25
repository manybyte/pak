# Create projects from template folders

<!-- fixture: github-libnes -->
<!-- no-pack -->

The GitHub template is a folder, not a packaged release. Everything in that folder is
copied, even files outside `files`; the copied manifest installs its own dependencies.

```text given github/acme/templates/refs
default main
main abc1234
v1.0 def5678
same abc1234
refs/heads/same def5678
```

```json given github/acme/templates/def5678/templates/unrom/.pak.json
{"pak":1,"files":[],"dependencies":{"libnes":{"pak":"github:manybyte/libnes@=0.2.0","profile":"unrom"}}}
```

```text given github/acme/templates/def5678/templates/unrom/src/main.c
int main(void) { return 0; }
```

```text given github/acme/templates/def5678/templates/unrom/.gitignore
.paks/
```

```text given github/acme/templates/def5678/outside.txt
never copied
```

```json given github/acme/templates/abc1234/.pak.json
{"pak":1,"files":[]}
```

```text given github/acme/templates/abc1234/default.txt
latest default branch, not the version tag
```

```console
$ (cd github/manybyte/libnes/2b3c4d5 && pak it >/dev/null)
$ pak create github:acme/templates/templates/unrom#v1.0 game
installed @manybyte/libnes 0.2.0, profile unrom
created game from github:acme/templates/templates/unrom#v1.0 at def5678
$ cmp game/.pak.json github/acme/templates/def5678/templates/unrom/.pak.json
$ cmp game/src/main.c github/acme/templates/def5678/templates/unrom/src/main.c
$ cmp game/.gitignore github/acme/templates/def5678/templates/unrom/.gitignore
$ test ! -e game/outside.txt && test ! -e game/templates
$ cd game
$ pak install --locked
up to date
$ cd ..
```

```json expect game/pak.lock
{"lockVersion":1,"packages":{"@manybyte/libnes@0.2.0":{"source":"github:manybyte/libnes","cksum":"sha256:[..]","installed":"sha256:[..]","rev":"2b3c4d5"}},"aliases":{"libnes":"@manybyte/libnes@0.2.0"}}
```

```console
$ pak create github:acme/templates default-project
up to date
created default-project from github:acme/templates at abc1234
$ cmp default-project/default.txt github/acme/templates/abc1234/default.txt
$ pak create github:acme/templates#abc1 commit-project
up to date
created commit-project from github:acme/templates#abc1 at abc1234
```

Local folders preserve bytes, empty folders, executable permissions and links. Nothing
substitutes the destination name into the manifest or files, and no script runs.

```json given local/.pak.json
{"pak":1,"files":[],"scripts":{"prepack":"touch script-ran"}}
```

```text given local/src/main.c
project_name stays project_name
```

```console
$ mkdir -p local/empty local/.git empty-target
$ printf '\000\377\001' > local/binary
$ printf '#!/bin/sh\nexit 0\n' > local/run.sh
$ chmod +x local/run.sh
$ ln -s src/main.c local/main-link
$ pak create ./local local-project
up to date
created local-project from ./local
$ diff -r local local-project --exclude=.paks --exclude=pak.lock
$ test -d local-project/empty && test -d local-project/.git && test -x local-project/run.sh
$ test "$(readlink local-project/main-link)" = src/main.c
$ test ! -e local-project/script-ran
$ pak create ./local empty-target
up to date
created empty-target from ./local
$ cmp local/binary empty-target/binary
$ pak create ./local "$PWD/absolute-project"
up to date
created [..]/absolute-project from ./local
$ cmp local/.pak.json absolute-project/.pak.json
```

An occupied target is unchanged. Failed sources and failed installs leave no new project,
and an existing empty target stays empty.

```text given occupied/keep.txt
keep this exactly
```

```json given broken/.pak.json
{"pak":1,"dependencies":{"@acme/missing":{"path":"../absent"}}}
```

```console
$ pak create ./local occupied
error: occupied isn't an empty folder
resolve: pak create ./local <new-path>
[exit 1]
$ pak create ./local local-project
error: local-project isn't an empty folder
resolve: pak create ./local <new-path>
[exit 1]
$ pak create ./absent missing-source
error: there's no ./absent
resolve: pak create <source> missing-source
[exit 1]
$ mkdir no-manifest
$ pak create ./no-manifest missing-manifest
error: ./no-manifest has no .pak.json
resolve: pak create <source> missing-manifest
[exit 1]
$ pak create github:acme/templates/absent missing-folder
error: github:acme/templates/absent has no .pak.json
resolve: pak create <source> missing-folder
[exit 1]
$ pak create github:acme/templates#absent missing-ref
error: github:acme/templates has no absent
resolve: pak create <source> missing-ref
[exit 1]
$ pak create github:acme/templates#same ambiguous-ref
error: github:acme/templates same is ambiguous
resolve: pak create <source> ambiguous-ref
[exit 1]
$ pak create github:acme/templates/../outside unsafe-folder
error: github:acme/templates/../outside isn't a template source
resolve: pak create <source> unsafe-folder
[exit 1]
$ pak create @acme/templates/templates/unrom registry-project
error: registry templates are not available yet: @acme/templates/templates/unrom
resolve: pak create github:<owner>/<repo> registry-project
[exit 1]
$ pak create ./broken failed-install
error: there's no ../absent/.pak.json
resolve: pak create <source> failed-install
[exit 1]
$ mkdir still-empty
$ pak create ./broken still-empty
error: there's no ../absent/.pak.json
resolve: pak create <source> still-empty
[exit 1]
$ test -d still-empty && test -z "$(ls -A still-empty)"
$ test ! -e missing-source && test ! -e missing-manifest && test ! -e missing-folder && test ! -e missing-ref && test ! -e ambiguous-ref && test ! -e unsafe-folder && test ! -e registry-project && test ! -e failed-install
$ test -z "$(find . -maxdepth 1 -name '.*.create-*' -print)"
```

```text tree occupied
occupied/keep.txt
```

```text expect occupied/keep.txt
keep this exactly
```

A template missing a dependency profile points to the template manifest, and leaves no target.

```json given missing-profile/.pak.json
{"pak":1,"dependencies":{"libnes":{"pak":"github:manybyte/libnes@0.1"}}}
```

```console
$ (cd github/manybyte/libnes/1a2b3c4 && pak it >/dev/null)
$ pak create ./missing-profile "$PWD/failed-profile"
error: libnes needs a profile: nrom, unrom, mmc1
resolve: add "profile" to libnes in the template's .pak.json
[exit 1]
$ test ! -e failed-profile
$ test -z "$(find . -maxdepth 1 -name '.*.create-*' -print)"
```

Template links cannot redirect installation outside the new project, including spellings
that a case-insensitive filesystem reads as `.paks`.

```json given linked-install/.pak.json
{"pak":1,"files":[]}
```

```console
$ mkdir outside-install
$ ln -s ../outside-install linked-install/.PAKS
$ pak create ./linked-install escaped-project
error: ./linked-install has a template entry pak can't copy: .PAKS
resolve: pak create <source> escaped-project
[exit 1]
$ test -z "$(ls -A outside-install)" && test ! -e escaped-project
```
