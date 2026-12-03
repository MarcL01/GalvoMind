# Tooling, local CI and platforms

Everything is driven by `cargo xtask` (a plain Rust binary in `xtask/`, no
extra installs). CI is local only ([ADR 0006](adr/0006-local-ci-and-dev-container.md)).

```sh
cargo xtask help
cargo xtask ci              # the full gate; run before every push
cargo xtask ci --quick      # fmt + clippy + tests (~1 min)
cargo xtask ci --linux      # same steps inside the dev container (Docker)
cargo xtask emulator        # desktop device emulator
cargo xtask web --serve     # browser suite on http://127.0.0.1:8080
cargo xtask fw build        # firmware (ESP toolchain or dev container)
cargo xtask fw flash        # flash + serial monitor
```

## What `ci` runs

| Step | Command | Needs |
|---|---|---|
| fmt | `cargo fmt --all --check` | stable |
| clippy (host) | `cargo clippy --workspace --all-targets -- -D warnings` | stable |
| clippy (web) | `cargo clippy -p web --target wasm32-unknown-unknown -- -D warnings` | wasm32 target |
| test | `cargo test --workspace` | stable |
| web bundle | `wasm-pack build web --release` + gzip size ≤ 2 MiB | `wasm-pack` |
| firmware | `cargo clippy --release -- -D warnings` in `firmware/` | nightly + ESP-IDF |

Steps whose tools are missing are **skipped** with a message; `--strict`
fails instead. `ci --linux` always runs strict.

## Platforms

| Where | Host crates, emulator | Web suite | Firmware |
|---|---|---|---|
| Windows, native | yes | yes (`cargo install wasm-pack`) | possible, slow and fiddly; prefer the container |
| Dev container (Linux) | yes (emulator needs a display: WSLg or X server) | yes | **yes, recommended** |
| macOS / Linux, native | yes | yes | yes (Espressif prerequisites) |

### Windows setup

1. [rustup](https://rustup.rs) (stable is pinned by `rust-toolchain.toml`;
   the `wasm32` target installs automatically).
2. For the browser suite: `cargo install wasm-pack`.
3. For the container: Docker Desktop with the WSL2 backend.
4. For flashing from Windows: `cargo install espflash`, then
   `espflash flash --monitor --partition-table firmware/partitions.csv <elf>`
   with the ELF built in the container, or use `usbipd-win` to pass the
   board's USB port into WSL2 and run `cargo xtask fw flash` there.

### Dev container

Open the folder in VS Code and choose **Reopen in Container**, or use the
devcontainer CLI. Image: `.devcontainer/Dockerfile`. The first firmware
build downloads ESP-IDF v5.5.4 into the `galvomind-espressif` volume and takes a
while; later builds are incremental.

Volumes (remove with `docker volume rm` to reset): `galvomind-cargo-target`,
`galvomind-cargo-registry`, `galvomind-espressif`.

## Toolchains

- Host and web: **stable**, `rust-version = 1.95` (Slint's FemtoVG renderer
  needs it).
- Firmware: **nightly** + `rust-src` (`firmware/rust-toolchain.toml`),
  `build-std`, target `riscv32imafc-esp-espidf`. `xtask` clears the stable
  toolchain variables before calling cargo in `firmware/` so this file takes
  effect, and gives the firmware its own target directory.

## Web bundle size

The suite is served from the 2 MiB `www` partition. `cargo xtask web`
builds with `opt-level = "z"`, fat LTO, one codegen unit, `panic = "abort"`
and stripping; that took the gzipped bundle from ~2.15 to ~1.65 MiB.
Watch the number `ci` prints; see [ADR 0002](adr/0002-web-ui-slint.md) for
options if it grows.

## After the first release

GitHub Actions, Linux only, running `cargo xtask ci --strict` in the dev
container image. Until then there is no `.github/workflows`.
