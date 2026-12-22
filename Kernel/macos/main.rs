//! Finder entry point. QEMU owns the window and the guest owns login.
mod github;
mod network;
mod screen;
#[path = "../update/mod.rs"]
mod update;
use network::Mode;
use std::env;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const PYTHON_FLAGS: [&str; 3] = ["-E", "-s", "-B"];

fn tool(key: &str, paths: &[&str]) -> Result<PathBuf, String> {
    let path = match env::var_os(key) {
        Some(value) => PathBuf::from(value),
        None => paths
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .unwrap_or_default(),
    };
    if path.is_absolute() && path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "Missing {key}. Expected an executable at {}",
            paths.join(" or ")
        ))
    }
}

fn probe(command: &mut Command, marker: &str, reason: &str) -> Result<(), String> {
    match command.stdin(Stdio::null()).output() {
        Ok(result)
            if result.status.success()
                && String::from_utf8_lossy(&result.stdout).contains(marker) =>
        {
            Ok(())
        }
        _ => Err(reason.into()),
    }
}

fn tools() -> Result<(PathBuf, PathBuf), String> {
    let qemu = tool(
        "QEMU",
        &[
            "/opt/homebrew/bin/qemu-system-aarch64",
            "/usr/local/bin/qemu-system-aarch64",
        ],
    )?;
    let python = tool(
        "LUMA_PYTHON",
        &[
            "/opt/homebrew/bin/python3",
            "/usr/local/bin/python3",
            "/usr/bin/python3",
        ],
    )?;
    probe(
        Command::new(&qemu).args(["-display", "none", "-cpu", "help"]),
        "cortex-a72",
        "QEMU with ARM64 CPU support is required",
    )?;
    probe(
        Command::new(&python)
            .args(PYTHON_FLAGS)
            .args(["-c", "import sys; print(sys.version_info >= (3, 9))"]),
        "True",
        "Python 3.9 or later is required",
    )?;
    Ok((qemu, python))
}

fn run(kernel: &Path, mode: Mode) -> Result<(), String> {
    for file in [
        "desktop.py",
        "locales/registry.json",
        "../Desktop/Morgenlicht.png",
        "../Desktop/Abendblau.png",
        "../Desktop/Luma-Licht.png",
    ] {
        if !kernel.join(file).is_file() {
            return Err(format!("Incomplete LumaOS.app. Missing {file}"));
        }
    }
    let mut header = [0; 20];
    if File::open(kernel.join("build/kernel.elf"))
        .and_then(|mut file| file.read_exact(&mut header))
        .is_err()
        || !header.starts_with(b"\x7fELF\x02\x01\x01")
        || header[16..] != [2, 0, 183, 0]
    {
        return Err("Missing or invalid ARM64 kernel executable".into());
    }
    #[cfg(signed_desktop)]
    update::verify_builtin(&kernel.join("build/kernel.elf"))?;
    let (qemu, python) = tools()?;
    probe(
        Command::new(&qemu).arg("-help"),
        "zoom-to-fit=on|off",
        "Install a current QEMU with Cocoa zoom-to-fit support",
    )?;
    let mut desktop = Command::new(&python);
    desktop
        .current_dir(kernel)
        .env("QEMU", &qemu)
        .stdin(Stdio::null())
        .args(PYTHON_FLAGS)
        .arg(kernel.join("desktop.py"));
    mode.configure(kernel, &mut desktop)?;
    if mode == Mode::Check {
        // desktop.py --check boots a test VM. Only validate imports here.
        probe(
            desktop.arg("--help"),
            "--windowed",
            "Cannot load the bundled desktop",
        )?;
        println!(
            "LumaOS.app OK\nPython {}\nQEMU {}",
            python.display(),
            qemu.display()
        );
        if let Some((w, h)) = screen::viewport() {
            println!("Full-screen viewport {w}x{h}");
        }
        return Ok(());
    }
    if let Some((w, h)) = screen::viewport() {
        desktop.env("LUMA_VIEWPORT", format!("{w}x{h}"));
    } else {
        desktop.env_remove("LUMA_VIEWPORT");
    }
    update::launch(&mut desktop, &kernel.join("build/kernel.elf"))
}

fn main() -> ExitCode {
    if env::args_os().nth(1).as_deref() == Some("--update".as_ref()) {
        return match update::cli(&env::args_os().skip(2).collect::<Vec<_>>()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Luma Update  {e}");
                ExitCode::FAILURE
            }
        };
    }
    let Ok(exe) = env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let Some(contents) = exe.ancestors().nth(2) else {
        return ExitCode::FAILURE;
    };
    let kernel = contents.join("Resources/Kernel");
    if env::args_os().nth(1).as_deref() == Some("--github".as_ref()) {
        return match github::cli(&kernel, &env::args_os().skip(2).collect::<Vec<_>>()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("Luma Code  {e}");
                ExitCode::FAILURE
            }
        };
    }
    const USAGE: &str = "LumaOS [--offline | --zunder | --network | --check | --help]";
    let unattended = env::var_os("LUMA_NO_GUIDE").as_deref() == Some("1".as_ref());
    let mut args = env::args_os().skip(1);
    let arg = args.next();
    if args.next().is_some() {
        eprintln!("Usage: {USAGE}");
        return ExitCode::from(2);
    }
    if matches!(
        arg.as_deref().and_then(|a| a.to_str()),
        Some("--help" | "-h")
    ) {
        println!("{}", update::HELP);
        println!("{}", github::HELP);
        println!(
            "{USAGE}
--offline starts without a network adapter.
--zunder waits for approval in the browser (Finder default).
--network enables guest networking at boot.
--check verifies the local tools and resources without starting the guest."
        );
        return ExitCode::SUCCESS;
    }
    let Some(mode) = Mode::parse(arg.as_deref(), unattended) else {
        eprintln!("Usage: {USAGE}");
        return ExitCode::from(2);
    };
    if let Err(message) = run(&kernel, mode) {
        eprintln!("LumaOS  {message}");
        let guide = kernel.join("macos/README.md");
        if mode != Mode::Check && !unattended && guide.is_file() {
            let _ = Command::new("/usr/bin/open").arg("-t").arg(guide).status();
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
