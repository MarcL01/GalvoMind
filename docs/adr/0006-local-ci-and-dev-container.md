# ADR 0006: Local-only CI and a dev container

**Status:** accepted (revisit at the first full release)

## Context

The project owner wants **no CI on GitHub** during development: every check
runs locally, triggered by a command (no git hooks). Development happens on
Windows; the firmware toolchain (ESP-IDF) is much easier on Linux.

## Decision

- **`cargo xtask ci`** is the gate before pushing. Steps: `fmt --check`,
  clippy `-D warnings` (host and `wasm32` web), tests, the web bundle with
  its 2 MiB gzipped budget, and a firmware clippy check. Missing tools are
  skipped with a note; `--strict` turns skips into failures.
- **Two platforms, both local:** run `cargo xtask ci` natively on Windows and
  `cargo xtask ci --linux` to run the same steps in the dev container image
  (Docker). `--quick` skips the web bundle and firmware.
- **Dev container (`.devcontainer/`)**: Debian with stable + nightly Rust,
  `wasm-pack`, `ldproxy`, `espflash` and the ESP-IDF prerequisites. Build
  output, the cargo registry and the ESP-IDF download live in named volumes
  (`galvomind-cargo-target`, `galvomind-cargo-registry`, `galvomind-espressif`).
- No `.github/workflows` until the first full release. Then: Linux-only
  GitHub Actions running `cargo xtask ci --strict` in the same image, and
  Windows checks are dropped.

## Consequences

- No CI minutes, no secrets in a public repo's CI, same commands for every
  contributor.
- Nothing *forces* the checks; contributors must run them. PR descriptions
  should say `cargo xtask ci` passed.
- Flashing from inside a container on Windows needs USB passthrough
  (`usbipd-win`), so flashing is usually done from the host with `espflash`
  (see `docs/tooling.md`).
