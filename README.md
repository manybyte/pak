# pak

pak is a package manager for retro C and assembly development. It packs, publishes and installs paks: versioned packages of headers, libraries, linker configs, sources and assets. It works from the command line and inside browser-based tools, and assumes no CPU, console or toolchain.

The format is defined in [docs/spec rev3.md](<docs/spec rev3.md>).

## Layout

```
Cargo.toml        the pak command line, and the workspace
src/              the command line
crates/
  core/           pak-core: the format rules; never touches disk, network or clock
  remote/         pak-remote: registries, GitHub and, later, the pak API
  wasm/           pak-wasm: pak-core for browsers
docs/spec rev3.md the format
agents/           how the code is written
```

## Development

Requires Rust 1.85 or newer.

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p pak-wasm --target wasm32-unknown-unknown
```

Code follows [agents/rust-style.md](agents/rust-style.md).

## License

MIT
