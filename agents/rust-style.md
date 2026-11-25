# Rust style

How pak's Rust is written. Modeled on Microsoft's [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) (version 2026.6), which build on the Rust team's [API Guidelines](https://rust-lang.github.io/api-guidelines/). Where this file is silent, follow those two, in that order. Bracketed ids such as `[M-IMPL-IO]` point to the matching Microsoft guideline.

**Must** always holds. **Should** holds unless the code says why not. The reason behind a rule matters more than its wording: understand it before working around it.

## Tooling

- Code must pass `cargo fmt --check` with the default settings. No `rustfmt.toml`.
- Code must pass `cargo clippy --workspace --all-targets -- -D warnings`, with `clippy::pedantic` enabled for the workspace. [M-STATIC-VERIFICATION]
- `crates/core/clippy.toml` bans file, network, process, clock and environment calls in `pak-core`, so a slip fails the lint run.
- A lint is silenced with `#[expect(lint, reason = "…")]`, never `#[allow]`, so the override fails once it is no longer needed. [M-LINT-OVERRIDE-EXPECT]
- Every crate uses the latest edition and takes its version, edition, minimum Rust version, lints and shared dependency versions from the workspace `Cargo.toml`. The minimum Rust version moves only when a feature needs it. [M-CARGO-WORKSPACE] [M-LATEST-EDITION] [M-MSRV]

## Layout

```
Cargo.toml        the pak command line, and the workspace
src/              the command line
crates/
  core/           the format: no disk, network, shell or clock
  remote/         talking to the network: registries, GitHub, later pak's own API
  wasm/           core for browsers; translates, holds no rules
```

- All library crates are siblings under `crates/`. [M-CRATES-FLAT-FOLDER]
- Business rules live only in `core`. The command line and `wasm` translate between their world and `core`, nothing more. [M-FFI-TRANSLATES]
- `lib.rs` and `main.rs` only declare modules and the public surface. Each module owns one job and is named for it; no `utils`, `helpers` or `common`. [M-BALANCED-MODULES]
- Each public item is reachable through one path. No glob re-exports, no preludes. [M-SINGLE-ITEM-PATH] [M-NO-GLOB-REEXPORTS] [M-NO-PRELUDE]

## The core never does I/O

This is the rule the rest of the design leans on. [M-IMPL-IO]

- `core` takes bytes, text and file lists as arguments and returns results. It never opens a file, reads the clock, spawns a process or touches the network.
- pak does use the network: registries, GitHub, and later its own API. That code lives in `remote`, and `core` never depends on it.
- A step that needs more data partway through, such as resolving dependencies one index file at a time, returns what it needs next. The caller fetches it and hands it back. `core` never calls out.
- So `core` builds for WebAssembly unchanged, and its tests need no network, temporary folders or mocks.

## Names

- Casing follows Rust: `snake_case` for functions, variables and modules, `PascalCase` for types and traits, `SCREAMING_SNAKE_CASE` for constants. [C-CASE]
- Full words: `directory`, `config`, `archive_path`, not `dir`, `cfg`, `apath`. Names the spec defines keep the spec's spelling (`cksum`, `pak`).
- Short as the module allows: `pack::Report`, not `pack::PackReport`. [M-SHORT-NAMES]
- No weasel words: no `Manager`, `Helper`, `Service`, `Data`, `Info`. Name what the thing is. [M-WEASEL-WORDS]
- Conversions follow `as_`, `to_`, `into_`. Getters have no `get_` prefix. [C-CONV] [C-GETTER]
- Booleans read as a fact: `is_yanked`, `has_profiles`.

## Types

- Prefer concrete types, then generics, then `dyn` traits. A trait appears only when two real implementations exist. [M-DI-HIERARCHY]
- A value with rules gets a type that enforces them on construction: `PackageName`, `Version`, `ArchivePath`. Code past that point trusts it. [M-STRONG-TYPES-GUARD]
- Paths inside an archive or manifest are their own type, never a bare `String` or `PathBuf`.
- Public types implement `Debug`. Types a person reads also implement `Display`. [M-PUBLIC-DEBUG] [M-PUBLIC-DISPLAY]
- No statics or global state. [M-AVOID-STATICS]

## Errors and panics

- `core` returns error structs, one per operation, each with a kind and enough context to name the file, field or package. [M-ERRORS-CANONICAL-STRUCTS]
- When a step can find several problems, such as pack finding two missing files, it reports all of them in one error, not the first.
- Errors convert with `From`, not scattered `map_err`. [M-FROM-ERROR]
- The command line may use `anyhow` to add context on the way out. [M-APP-ERROR]
- A panic means a bug in pak, never bad input. Untrusted input (manifests, archives, registry files) must never panic. [M-PANIC-ON-BUG]
- No `unwrap` outside tests. `expect` only where the code has just proven the value exists, with a message saying why.
- No `unsafe`. [M-UNSAFE]

## Output

- `core` never prints. It returns what happened, and the host decides how to show it.
- The command line prints through one output module, so every command reports in the same shape.

## Comments and docs

- Comments say why, never what. No commented-out code, no change history, no task notes.
- Every public item has a doc comment whose first sentence fits on one line. [M-FIRST-DOC-SENTENCE]
- Each module starts with a short `//!` saying what it owns. [M-MODULE-DOCS]
- Design decisions belong in `docs/`, not in the code. [M-NO-META-DESIGN-DOCUMENTATION]

## Tests

- Unit tests sit beside the code in `#[cfg(test)] mod tests`. Tests that drive a whole command live under `tests/`. [M-INTEGRATION-TESTS]
- Each test names the behavior it checks: `pack_fails_when_two_files_share_a_path`.
- Expected values are written out, never computed by the code under test. [M-TAUTOLOGICAL-TESTS]
- Every failure the spec names has a test that sees it fail.
- Input from outside, such as manifests, archives and registry files, gets tests with hostile cases: escaping paths, case collisions, oversized entries.

## Dependencies

- A dependency must earn its place: maintained, small, permissively licensed, and building for WebAssembly if `core` uses it.
- Versions are declared once, in the workspace.
- Features are additive. [M-FEATURES-ADDITIVE]

## Not adopted

- **mimalloc and `target-cpu`** [M-MIMALLOC-APPS] [M-TARGET-CPU]. pak is a short-lived command that ships to every machine, so it builds for the generic target with the default allocator.
- **Structured telemetry** [M-LOG-STRUCTURED], until pak's API exists. The command line's output is its report. The API service adopts it when it is built.

## Async

- `core` is never async; it does no I/O, so it has nothing to await.
- `remote` and anything that serves the API may be async, and its public functions are `async fn`, not functions returning a future. [M-ASYNC-FN]
