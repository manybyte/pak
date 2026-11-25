## Code

- Rust code follows `agents/rust-style.md`.
- `docs/spec rev3.md` is the format. Where code and spec disagree, the spec wins or the spec is changed first.
- `pak-core` does no I/O; `crates/core/clippy.toml` fails the lint run on a slip.

## Before calling a change done

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p pak-wasm --target wasm32-unknown-unknown
devops/wasi
```

<!-- tasky:compact-instructions:start -->
## Compact Instructions

Route every action on the data root (`.agents/tasky/`) through a `references/*.md` playbook under `~/.claude/skills/tasky/`. "Create a task" / "track this as work" → `structure.md`, even mid-flow on another task. Before the first action that changes a file or produces a deliverable, or on an ask reporting work finished or ticking a criterion, run the Tracked-Work Check in `navigate.md`. On a match, route through `execute.md`. Never create a task; that is `structure.md`. Two or more equal matches → ask which. When a task completes, the hand-back takes the form in `references/report.md`: `STATUS:` first, every line something that matters to the user, a `DECIDE:` line only when the user must decide something.
<!-- tasky:compact-instructions:end -->
