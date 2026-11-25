# Stories

Each story is one thing a person does with pak, start to finish, written as what they type and
exactly what they see. `cargo test --test stories` runs them. A story stays switched off
(`#[ignore]` in `tests/stories.rs`) until the work it describes is built; then its line loses
the `#[ignore]` and it must pass from then on. To watch every story fail or pass:

```sh
cargo test --test stories -- --include-ignored
```

## Reading a story

| Block | What it does |
| --- | --- |
| ```` ```json given .pak.json ```` | Writes that file, at that point in the story |
| ```` ```text given-zip x.pak ```` | Writes a zip, one `entry => content` per line, for archives `pak it` would never make |
| ```` ```console ```` | Runs each `$` line in `sh` and checks its output. A last line `[exit 1]` expects that exit code; otherwise 0 |
| ```` ```json expect .pak.json ```` | Checks that file. JSON and `pak.lock` compare by value, so spacing and key order don't matter |
| ```` ```text tree .paks ```` | Checks every file under that folder, sorted |

In output, `[..]` stands for any text within a line, and a line `...` for any number of lines.
Checksums and sizes are always `[..]`.

`<!-- fixture: name -->` copies `fixtures/name/` into the story's folder first;
`<!-- fixture: name in dir -->` copies it into `dir/` instead.

## The fake GitHub

Stories never touch the network. They set `PAK_TEST_GITHUB` to a folder laid out like this,
and pak's GitHub client must read from it when it is set:

```
github/<owner>/<repo>/refs        one "<ref> <commit>" per line; "default <branch>" names the default branch
github/<owner>/<repo>/<commit>/   the repo's files at that commit
```

Before each `console` block the runner runs `pak it` in every commit folder that has a
`.pak.json` and no `.pak` file yet, as the repo's author would have before pushing.
`<!-- no-pack -->` turns that off for a story.

## The stories

Making a package

- 01 init a project
- 02 init a library
- 03 init where one exists
- 04 pack libnes
- 05 pack leaves out what never ships
- 06 pack with files missing
- 07 pack two files one place
- 08 pack a project with no name
- 09 prepack builds first

Using packages from GitHub

- 10 add from GitHub
- 11 add without a profile
- 12 paths for the build
- 13 a new release
- 14 CI with --locked
- 15 a library pins exact versions
- 16 repo without version tags
- 17 tag holds another version
- 18 repo without its pak file
- 19 typos and missing versions
- 20 prerelease tags
- 21 hand-edited package
- 22 two versions need "use"
- 23 version conflict
- 24 hostile archives
- 25 remove

Forks and look-alikes

- 26 fork with its own name
- 27 fork that kept the name
- 28 same header in two packages
- 29 two packages share one libnes

Packages from this machine

- 30 add a local pak file
- 31 add a local folder
- 33 install several pak files
- 51 install starts a project
- 52 override a dependency’s dependency

## How pak talks

Every story holds to the same shape, so pak feels like one tool:

- Success is one short line per thing done, starting with what happened: `added`, `installed`,
  `updated`, `removed`, `packed`. A run with nothing to do prints `up to date`.
- A problem prints `error: <what is wrong>`, then `resolve: <what to do>` when there is a next step,
  and exits 1. Nothing is half-done: a failed command leaves every file as it was.
- A warning prints `warning: <what>` and the command carries on.
- Output never depends on a terminal. In a terminal `pak install <pkg>` may ask for a missing profile;
  everywhere else it fails with the choices listed, and the stories check that path.
