# core

The shared Rust core (decision 002).

| Path | Role |
|---|---|
| `flim-core/` | The library the apps link |
| `flim-cli/` | Drives the core against Signal with dedicated test accounts |
| `uniffi-bindgen/` | Makes the Swift interface |
| `vendor/` | Patched copies of other projects, see its README |

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo deny check licenses
cargo run -p flim-cli -- --help
```

From here, `./cli` is short for `cargo run -p flim-cli --` (the script [cli](cli)).

`FLIM_LOG=info` turns on the libraries' logs in the CLI. They contain full account identifiers, so use it with test accounts only and do not share them.
