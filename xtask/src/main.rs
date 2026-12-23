// SPDX-License-Identifier: GPL-2.0-only

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "\
FERRIX xtask

USAGE:
    cargo xtask build --arch <x86_64|aarch64|all> [--release]
    cargo xtask run   --arch <x86_64|aarch64>     [--release]

ENVIRONMENT:
    QEMU_X86_64   Path to qemu-system-x86_64 (default: from PATH)
    QEMU_AARCH64  Path to qemu-system-aarch64 (default: from PATH)
";

const ARCHES: [&str; 2] = ["x86_64", "aarch64"];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("xtask: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let command = match args.next() {
        Some(c) if c == "-h" || c == "--help" => {
            print!("{USAGE}");
            return Ok(());
        }
        Some(c) => c,
        None => return Err(format!("missing command\n\n{USAGE}")),
    };

    let mut arch: Option<String> = None;
    let mut release = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--release" => release = true,
            "--arch" => {
                arch = Some(args.next().ok_or("--arch requires a value")?);
            }
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
    }

    let arch = arch.ok_or("--arch is required (x86_64, aarch64, or all)")?;

    match command.as_str() {
        "build" => {
            let targets = resolve_arches(&arch)?;
            for target in targets {
                build(target, release)?;
            }
            Ok(())
        }
        "run" => {
            if arch == "all" {
                return Err("`run` accepts exactly one arch".into());
            }
            let target = resolve_arches(&arch)?[0];
            build(target, release)?;
            run_qemu(target, release)
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    }
}

fn resolve_arches(arch: &str) -> Result<Vec<&'static str>, String> {
    if arch == "all" {
        return Ok(ARCHES.to_vec());
    }
    ARCHES
        .iter()
        .copied()
        .find(|a| *a == arch)
        .map(|a| vec![a])
        .ok_or_else(|| format!("unsupported arch `{arch}` (expected x86_64, aarch64, or all)"))
}

fn target_triple(arch: &str) -> &'static str {
    match arch {
        "x86_64" => "x86_64-unknown-none",
        "aarch64" => "aarch64-unknown-none",
        _ => unreachable!(),
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must live inside the workspace")
        .to_path_buf()
}

fn profile_dir(release: bool) -> &'static str {
    if release { "release" } else { "debug" }
}

fn kernel_path(root: &Path, arch: &str, release: bool) -> PathBuf {
    root.join("target")
        .join(target_triple(arch))
        .join(profile_dir(release))
        .join("ferrix-kernel")
}

/// Path to the image passed to QEMU.
///
/// x86_64 uses a flat Multiboot image (QEMU only accepts a 32-bit ELF for the
/// non-HAS_ADDR path, and our kernel is 64-bit). aarch64 boots the ELF directly.
fn run_image_path(root: &Path, arch: &str, release: bool) -> PathBuf {
    if arch == "x86_64" {
        kernel_path(root, arch, release).with_extension("bin")
    } else {
        kernel_path(root, arch, release)
    }
}

fn make_flat_image(elf: &Path) -> Result<PathBuf, String> {
    let objcopy = env::var("OBJCOPY").unwrap_or_else(|_| "objcopy".into());
    let flat = elf.with_extension("bin");

    let status = Command::new(objcopy)
        .args(["-O", "binary"])
        .arg(elf)
        .arg(&flat)
        .status()
        .map_err(|e| format!("failed to run objcopy: {e}"))?;
    if !status.success() {
        return Err(format!("objcopy failed with {status}"));
    }
    Ok(flat)
}

fn build(arch: &str, release: bool) -> Result<(), String> {
    let root = workspace_root();
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());

    let mut cmd = Command::new(cargo);
    cmd.current_dir(&root)
        .args(["build", "--package", "ferrix-kernel", "--target", target_triple(arch)]);
    if release {
        cmd.arg("--release");
    }

    eprintln!("[xtask] building ferrix-kernel for {arch}{}", if release { " (release)" } else { "" });
    let status = cmd.status().map_err(|e| format!("failed to run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build failed for {arch}"));
    }

    let path = kernel_path(&root, arch, release);
    if !path.exists() {
        return Err(format!("kernel artifact not found at {}", path.display()));
    }

    if arch == "x86_64" {
        let flat = make_flat_image(&path)?;
        eprintln!("[xtask] built {}", flat.display());
    } else {
        eprintln!("[xtask] built {}", path.display());
    }
    Ok(())
}

fn run_qemu(arch: &str, release: bool) -> Result<(), String> {
    let root = workspace_root();
    let kernel = run_image_path(&root, arch, release);
    let kernel_str = kernel
        .to_str()
        .ok_or("kernel path is not valid UTF-8")?
        .to_string();

    let mut cmd = match arch {
        "x86_64" => {
            let qemu = env::var("QEMU_X86_64").unwrap_or_else(|_| "qemu-system-x86_64".into());
            let mut c = Command::new(qemu);
            c.args([
                "-kernel",
                &kernel_str,
                "-serial",
                "stdio",
                "-display",
                "none",
                "-monitor",
                "none",
                "-no-reboot",
                "-m",
                "256M",
            ]);
            c
        }
        "aarch64" => {
            let qemu = env::var("QEMU_AARCH64").unwrap_or_else(|_| "qemu-system-aarch64".into());
            let mut c = Command::new(qemu);
            c.args([
                "-machine",
                "virt",
                "-cpu",
                "cortex-a72",
                "-kernel",
                &kernel_str,
                "-serial",
                "stdio",
                "-display",
                "none",
                "-monitor",
                "none",
                "-no-reboot",
                "-m",
                "256M",
            ]);
            c
        }
        _ => unreachable!(),
    };

    eprintln!("[xtask] launching QEMU for {arch}");
    let status = cmd
        .status()
        .map_err(|e| format!("failed to launch QEMU for {arch}: {e}"))?;
    if !status.success() {
        return Err(format!("QEMU exited with {status}"));
    }
    Ok(())
}
