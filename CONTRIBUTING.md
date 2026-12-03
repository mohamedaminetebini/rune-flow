# Contributing

Issues and pull requests are welcome. For a large change, open an issue first.

Before sending a pull request, run what CI runs:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Behaviour changes need a test. The tests drive a headless `rune::Runtime`, so no window or
pointer is needed; see the ones in `crates/rune-flow/src/lib.rs`.

Updating Rune means changing the `rev` in `Cargo.toml` (every line of it) and in the README.
