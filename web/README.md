# Web suite (browser build)

The suite UI lives in [`crates/suite-ui`](../crates/suite-ui) (Slint). This
crate compiles it to WebAssembly for the browser; the desktop emulator runs
the same UI natively. See [docs/web-suite.md](../docs/web-suite.md).

```sh
cargo xtask web          # wasm-pack build into web/pkg + gzip size budget check
cargo xtask web --serve  # same, then serve web/ on http://127.0.0.1:8080
cargo xtask web --dev    # unoptimised, faster build
```

Requires `wasm-pack` (`cargo install wasm-pack`).
