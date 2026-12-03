//! `cargo xtask <task>`: local CI and developer tasks.
//!
//! CI is local by design (ADR 0006): nothing runs on GitHub until the first
//! full release. `cargo xtask ci` is the gate before every push.

mod serve;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

const HELP: &str = "\
cargo xtask <task> [options]

  ci [--quick] [--strict] [--linux]
                            Local CI: fmt, clippy (host + wasm32), tests,
                            web bundle + size budget, firmware check.
                            --quick  fmt + clippy + tests only
                            --strict fail (not skip) when a tool is missing
                            --linux  run it inside the dev container image
                                     (needs Docker; implies --strict)
  web [--dev] [--serve]     Build the browser suite into web/pkg (wasm-pack).
                            --serve  then serve web/ on http://127.0.0.1:8080
  emulator [--release]      Run the desktop device emulator
  fw <build|check|flash>    Firmware (needs the ESP toolchain or dev container)
  help                      This text
";

/// Gzipped web bundle must fit the `www` flash partition (partitions.csv).
const WEB_BUDGET_BYTES: u64 = 2 * 1024 * 1024;

type Result<T = ()> = std::result::Result<T, String>;
type Step = Box<dyn Fn() -> Result>;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let (task, opts) = args
        .split_first()
        .map_or(("help", &[][..]), |(t, o)| (t.as_str(), o));
    let has = |flag: &str| opts.iter().any(|o| o == flag);
    let result = match task {
        "ci" if has("--linux") => ci_linux(has("--quick")),
        "ci" => ci(has("--quick"), has("--strict")),
        "web" => web(!has("--dev")).and_then(|()| {
            if has("--serve") {
                serve::run(&root().join("web"), 8080)
            } else {
                Ok(())
            }
        }),
        "emulator" => {
            let mut a = vec!["run", "-p", "emulator"];
            if has("--release") {
                a.push("--release");
            }
            cargo(&a)
        }
        "fw" => firmware(opts.first().map_or("build", String::as_str)),
        "help" | "-h" | "--help" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown task `{other}`\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("\nxtask: {e}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

fn run(cmd: &mut Command) -> Result {
    let shown = format!("{cmd:?}").replace('"', "");
    let status = cmd
        .current_dir(cmd.get_current_dir().map_or_else(root, Path::to_path_buf))
        .status()
        .map_err(|e| format!("could not start `{shown}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{shown}` failed ({status})"))
    }
}

fn cargo(args: &[&str]) -> Result {
    run(Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into())).args(args))
}

fn have(tool: &str) -> bool {
    Command::new(tool)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn ci(quick: bool, strict: bool) -> Result {
    let mut steps: Vec<(&str, Step)> = vec![
        ("fmt", Box::new(|| cargo(&["fmt", "--all", "--check"]))),
        (
            "clippy (host)",
            Box::new(|| {
                cargo(&[
                    "clippy",
                    "--workspace",
                    "--all-targets",
                    "--",
                    "-D",
                    "warnings",
                ])
            }),
        ),
        (
            "clippy (wasm32 web)",
            Box::new(|| {
                cargo(&[
                    "clippy",
                    "-p",
                    "web",
                    "--target",
                    "wasm32-unknown-unknown",
                    "--",
                    "-D",
                    "warnings",
                ])
            }),
        ),
        ("test", Box::new(|| cargo(&["test", "--workspace"]))),
    ];
    if !quick {
        steps.push((
            "web bundle + size budget",
            Box::new(move || {
                if have("wasm-pack") {
                    web(true)
                } else {
                    skip("wasm-pack not installed", strict)
                }
            }),
        ));
        steps.push((
            "firmware check",
            Box::new(move || {
                if have("ldproxy") || env::var_os("IDF_PATH").is_some() {
                    firmware("check")
                } else {
                    skip(
                        "ESP toolchain not installed (use the dev container)",
                        strict,
                    )
                }
            }),
        ));
    }

    let started = Instant::now();
    let mut failed = Vec::new();
    for (name, step) in &steps {
        println!("\n==> {name}");
        let t = Instant::now();
        match step() {
            Ok(()) => println!("<== {name}: ok ({:.1}s)", t.elapsed().as_secs_f32()),
            Err(e) => {
                println!("<== {name}: FAILED: {e}");
                failed.push(*name);
            }
        }
    }
    println!(
        "\nci: {} steps in {:.0}s on {}",
        steps.len(),
        started.elapsed().as_secs_f32(),
        env::consts::OS
    );
    if failed.is_empty() {
        println!("ci: all green");
        Ok(())
    } else {
        Err(format!("failed: {}", failed.join(", ")))
    }
}

/// Run CI inside the dev container image, e.g. from Windows. Caches live in
/// named Docker volumes (`galvomind-*`), so repeat runs are incremental.
fn ci_linux(quick: bool) -> Result {
    const IMAGE: &str = "galvomind-dev";
    if !have("docker") {
        return Err("Docker is not installed (docs/tooling.md: dev container)".into());
    }
    let devcontainer = root().join(".devcontainer");
    run(Command::new("docker")
        .args(["build", "-t", IMAGE])
        .arg(&devcontainer))?;
    let mount = format!("type=bind,source={},target=/work", root().display());
    let mut cmd = Command::new("docker");
    cmd.args(["run", "--rm", "--mount", &mount, "-w", "/work"])
        .args(["-v", "galvomind-cargo-target:/cargo-target"])
        .args(["-v", "galvomind-cargo-registry:/usr/local/cargo/registry"])
        .args(["-v", "galvomind-espressif:/home/dev/.espressif"])
        .args([IMAGE, "cargo", "xtask", "ci", "--strict"]);
    if quick {
        cmd.arg("--quick");
    }
    run(&mut cmd)
}

fn skip(why: &str, strict: bool) -> Result {
    if strict {
        Err(why.to_string())
    } else {
        println!("    skipped: {why}");
        Ok(())
    }
}

/// Build the browser suite with wasm-pack and check it fits the flash budget.
fn web(release: bool) -> Result {
    let mut cmd = Command::new("wasm-pack");
    cmd.args([
        "build",
        "web",
        "--target",
        "web",
        "--out-dir",
        "pkg",
        "--no-pack",
    ]);
    cmd.arg(if release { "--release" } else { "--dev" });
    if release {
        // Size over speed for the browser bundle only; native release builds
        // (emulator) keep the workspace profile. ~2.15 -> ~1.65 MiB gzipped.
        for (k, v) in [
            ("CARGO_PROFILE_RELEASE_OPT_LEVEL", "z"),
            ("CARGO_PROFILE_RELEASE_LTO", "fat"),
            ("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),
            ("CARGO_PROFILE_RELEASE_PANIC", "abort"),
            ("CARGO_PROFILE_RELEASE_STRIP", "true"),
        ] {
            cmd.env(k, v);
        }
    }
    run(&mut cmd)?;

    let pkg = root().join("web").join("pkg");
    let mut total = 0;
    for entry in std::fs::read_dir(&pkg).map_err(|e| format!("{}: {e}", pkg.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_file() {
            total += gzip_len(&path)?;
        }
    }
    let html = root().join("web").join("index.html");
    total += gzip_len(&html)?;
    println!(
        "    web bundle: {:.2} MiB gzipped (budget {:.2} MiB, `www` partition)",
        mib(total),
        mib(WEB_BUDGET_BYTES)
    );
    if release && total > WEB_BUDGET_BYTES {
        return Err("web bundle exceeds the flash budget".into());
    }
    Ok(())
}

fn gzip_len(path: &Path) -> Result<u64> {
    use std::io::Write;
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(&data).map_err(|e| e.to_string())?;
    Ok(gz.finish().map_err(|e| e.to_string())?.len() as u64)
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// Firmware is a separate workspace with its own (nightly) toolchain. Strip
/// the variables the outer stable `cargo` exported so `firmware/rust-toolchain.toml`
/// and `firmware/.cargo/config.toml` take effect, and keep its build output
/// apart from the stable host builds.
fn firmware(action: &str) -> Result {
    let args: &[&str] = match action {
        "build" => &["build", "--release"],
        "check" => &["clippy", "--release", "--", "-D", "warnings"],
        "flash" => &["run", "--release"],
        other => {
            return Err(format!(
                "unknown firmware action `{other}` (build|check|flash)"
            ));
        }
    };
    let mut cmd = Command::new("cargo");
    cmd.args(args).current_dir(root().join("firmware"));
    for var in [
        "RUSTUP_TOOLCHAIN",
        "CARGO",
        "RUSTC",
        "RUSTDOC",
        "CARGO_MANIFEST_DIR",
        "CARGO_PKG_NAME",
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
    ] {
        cmd.env_remove(var);
    }
    if let Some(dir) = env::var_os("CARGO_TARGET_DIR") {
        cmd.env("CARGO_TARGET_DIR", PathBuf::from(dir).join("firmware"));
    }
    run(&mut cmd)
}
