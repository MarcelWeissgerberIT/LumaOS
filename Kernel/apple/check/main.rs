//! LumaCheck is a local macOS diagnostic. All inputs are read through
//! fixed system queries. Nothing in this executable can initiate an install.
mod hardware;
#[path = "../profile.rs"]
mod profile;
mod report;
mod storage;
mod usb;
use hardware::keyboard;
use hardware::Hardware;
use std::io::{self, Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};
use storage::{startup, Storage};

const VERSION: &str = "0.10.11";
const GIB: u64 = 1 << 30;

fn probe(path: &str, args: &[&str]) -> Option<String> {
    // No shell, PATH lookup, prompting, privilege escalation or raw error text.
    let mut child = Command::new(path)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    const MAX: u64 = 2 << 20;
    let mut pipe = child.stdout.take()?.take(MAX + 1);
    let deadline = Instant::now() + Duration::from_secs(5);
    let reader = thread::spawn(move || {
        let mut text = String::new();
        pipe.read_to_string(&mut text).ok()?;
        (text.len() <= MAX as usize).then_some(text)
    });
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !ok {
        return None;
    }
    reader.join().ok()?
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Format {
    Terminal,
    Brief,
    Markdown,
    Json,
}

#[derive(Debug)]
struct Options {
    lang: String,
    format: Format,
    plan: Option<u64>,
    require_profile: bool,
    only: bool,
    usb: bool,
    keyboard: bool,
    startup: bool,
    help: bool,
}
impl Options {
    fn new() -> Self {
        let user = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|k| env::var(k).ok())
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        let short = user.split(['_', '-', '.']).next().unwrap_or("");
        Self {
            lang: if report::strings(short).is_some() {
                short
            } else {
                "en"
            }
            .to_owned(),
            format: Format::Terminal,
            plan: None,
            require_profile: false,
            only: false,
            usb: false,
            keyboard: false,
            startup: false,
            help: false,
        }
    }
    fn parse(&mut self, args: impl Iterator<Item = String>) -> Result<(), ()> {
        let mut args = args;
        let mut explicit = false;
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--lang" if !explicit => {
                    let s = args.next().ok_or(())?;
                    report::strings(&s).ok_or(())?;
                    self.lang = s;
                    explicit = true;
                }
                "--markdown" if self.format == Format::Terminal => self.format = Format::Markdown,
                "--json" if self.format == Format::Terminal => self.format = Format::Json,
                "--brief" if self.format == Format::Terminal => self.format = Format::Brief,
                "--plan-gib" if self.plan.is_none() => {
                    let raw = args.next().ok_or(())?;
                    if !raw.bytes().all(|c| c.is_ascii_digit()) {
                        return Err(());
                    }
                    let n = raw
                        .parse::<u64>()
                        .map_err(|_| ())?
                        .checked_mul(GIB)
                        .ok_or(())?;
                    if n == 0 {
                        return Err(());
                    }
                    self.plan = Some(n);
                }
                "--require-profile" if !self.require_profile => self.require_profile = true,
                "--luma-only" if !self.only => self.only = true,
                "--usb" if !self.usb => self.usb = true,
                "--keyboard" if !self.keyboard => self.keyboard = true,
                "--startup" if !self.startup => self.startup = true,
                "-h" | "--help" => self.help = true,
                _ => return Err(()),
            }
        }
        let scoped = [self.usb, self.keyboard, self.startup]
            .into_iter()
            .filter(|&v| v)
            .count();
        if self.format == Format::Brief && (self.plan.is_some() || self.only)
            || self.only && self.require_profile
            || scoped > 1
            || scoped == 1
                && (self.only
                    || self.require_profile
                    || self.plan.is_some()
                    || self.format == Format::Brief)
        {
            return Err(());
        }
        Ok(())
    }
}

struct Scan {
    only: bool,
    hw: Hardware,
    disk: Storage,
    peer: Option<bool>,
    plan: Option<u64>,
}
impl Scan {
    // Independent of the APFS inventory. No model in this release has
    // demonstrated a physical boot, persistent native I/O and recovery.
    fn blockers(&self) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if self.hw.status() != "match" {
            reasons.push(self.hw.status());
        }
        if self.layout() != "observed" {
            reasons.push(self.layout());
        }
        if self.disk.system != Some(true)
            || self.disk.preboot != Some(true)
            || self.disk.recovery != Some(true)
        {
            reasons.push("apfs_roles_unconfirmed");
        }
        reasons.extend([
            "physical_boot_unverified",
            "native_input_pending",
            "native_storage_pending",
            "firmware_updates_pending",
            "standalone_recovery_pending",
        ]);
        reasons
    }

    fn layout(&self) -> &'static str {
        let disk = self.disk;
        let fields = [disk.apfs, disk.internal, disk.ssd, disk.writable];
        if fields.contains(&Some(false)) {
            return "unsuitable";
        }
        if fields.contains(&None) || disk.total.is_none() || disk.free.is_none() {
            return "uncertain";
        }
        if matches!((self.plan, disk.free), (Some(n),Some(free)) if n>free) {
            return "insufficient";
        }
        "observed"
    }
}

fn main() -> ExitCode {
    let mut opts = Options::new();
    if opts
        .parse(
            env::args_os()
                .skip(1)
                .map(|s| s.into_string().unwrap_or_default()),
        )
        .is_err()
    {
        eprintln!("{}", report::label(&opts.lang, "option_error"));
        return ExitCode::from(2);
    }
    if opts.help {
        print!("{}", report::help(&opts.lang));
        return ExitCode::SUCCESS;
    }
    if !cfg!(target_os = "macos") {
        eprintln!("LumaCheck {} · macOS", VERSION);
        return ExitCode::from(2);
    }
    // Scoped queries do not run the other probes. Only the local startup
    // assessment needs the APFS inventory.
    if opts.usb || opts.keyboard || opts.startup {
        let (text, observed) = if opts.startup {
            let hw = hardware::identity();
            let status = startup::detect(&hw);
            (
                report::startup(&hw, status, &opts.lang, opts.format),
                status.location().is_some(),
            )
        } else if opts.keyboard {
            let (hw, status) = keyboard::detect();
            (
                report::keyboard(&hw, status, &opts.lang, opts.format),
                status == keyboard::Status::Observed,
            )
        } else {
            let model = usb::detect();
            (
                report::usb(model.as_deref(), &opts.lang, opts.format),
                model.is_some(),
            )
        };
        if io::stdout().write_all(text.as_bytes()).is_err() {
            return ExitCode::from(2);
        }
        return if observed {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let brief = opts.format == Format::Brief;
    let scan = Scan {
        only: opts.only,
        hw: hardware::detect(),
        disk: if brief {
            Storage::default()
        } else {
            storage::detect()
        },
        peer: if brief { None } else { hardware::usb_peer() },
        plan: opts.plan,
    };
    let text = match opts.format {
        Format::Brief => report::brief(&scan.hw, &opts.lang),
        Format::Json => report::json(&scan),
        _ => report::summary(&scan, &opts.lang, opts.format == Format::Markdown),
    };
    if io::stdout().write_all(text.as_bytes()).is_err() {
        return ExitCode::from(2);
    }
    if opts.only && !scan.blockers().is_empty() {
        return ExitCode::from(3);
    }
    if opts.require_profile && scan.hw.status() != "match" {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests;
