# Web suite

Leptos CSR app compiled to WebAssembly and served from the device's flash.
See [docs/web-suite.md](../docs/web-suite.md).

```sh
cargo install trunk
trunk serve              # dev server on http://127.0.0.1:8080
trunk build --release    # output in dist/ -> gzip -> device `www` partition
```

Point the dev server at a running device or simulator with the `[[proxy]]`
section in `Trunk.toml`.
