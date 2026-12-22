//! Independent, per-user supervisor of the ARM64 desktop guest.
//! Only the signed guest image can be changed. Host executables, network
//! policy and the built-in rescue image are outside the guest's authority.
#[allow(dead_code)]
mod ed25519;
#[allow(dead_code)]
mod manifest;
mod store;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests;

use manifest::{Manifest, MANIFEST_SIZE};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use store::{load, regular, save, State, Store};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const PUBLIC: &[u8; 32] = include_bytes!("preview.pub");
const BUNDLED: u64 = 1011;
const VERSION: &str = "0.10.11";
const TARGET: &str = "desktop-arm64";
const LIMIT: u64 = 32 << 20;
const FEED: &str =
    "https://raw.githubusercontent.com/MarcelWeissgerberIT/LumaOS/main/Kernel/update/preview.luma";
const RELEASES: &str = "https://github.com/MarcelWeissgerberIT/LumaOS/releases/download";

// Published bundles also authenticate their built-in fallback. A local
// developer build can boot a newly compiled ELF without a release key.
#[cfg(signed_desktop)]
pub fn verify_builtin(path: &Path) -> std::result::Result<(), String> {
    let check = || -> Result<()> {
        let catalog = signed(include_bytes!("preview.luma"), PUBLIC, None)?;
        if catalog.sequence != BUNDLED || catalog.version != VERSION {
            return Err("Wrong built-in release".into());
        }
        payload(&catalog, &load(path, LIMIT)?)?;
        Ok(())
    };
    check().map_err(|e| e.to_string())
}

pub const HELP: &str = "LumaOS --update status | check | prepare | auto-on | auto-off
LumaOS --update install CATALOG KERNEL
LumaOS --update verify CATALOG KERNEL
LumaOS --update verify-app CATALOG ZIP
Only check and prepare contact GitHub. Auto-on opts into a daily check on quit.
Install and prepare stage a trial for the next desktop start. Close the VM first.";

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

// Fixed HTTPS transport on macOS, with no curl configuration or credentials.
// Require exact response bounds here even if a transport ignores its limit.
fn download(url: &str, length: u64) -> Result<Vec<u8>> {
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args([
            "-q",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "4",
            "--connect-timeout",
            "8",
            "--max-time",
            "60",
            "--max-filesize",
        ])
        .arg(length.to_string())
        .arg("--")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut data = Vec::new();
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(length + 1)
        .read_to_end(&mut data);
    if result.is_err() || data.len() as u64 > length {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if !status.success() || data.len() as u64 != length {
        return Err("Incomplete update download".into());
    }
    Ok(data)
}

fn signed(data: &[u8], public: &[u8; 32], time: Option<u64>) -> Result<Manifest> {
    let m = manifest::verify(data, public, TARGET, time)?;
    if !(64..=LIMIT).contains(&m.length) {
        return Err("Unsupported kernel size".into());
    }
    Ok(m)
}

fn payload(m: &Manifest, data: &[u8]) -> Result<()> {
    if !m.matches(data)
        || data.len() < 64
        || !data.starts_with(b"\x7fELF\x02\x01\x01")
        || data[16..20] != [2, 0, 183, 0]
    {
        return Err("Invalid or damaged signed AArch64 image".into());
    }
    Ok(())
}

fn home() -> Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("Missing HOME")?);
    if !home.is_absolute() {
        return Err("Expected absolute HOME".into());
    }
    Ok(home.join("Library/Application Support/LumaOS"))
}

struct Service {
    db: Store,
    public: [u8; 32],
}

impl Service {
    fn open() -> Result<Self> {
        Ok(Self {
            db: Store::open(&home()?)?,
            public: *PUBLIC,
        })
    }
    fn read_catalog(&self, seq: u64, current: bool) -> Result<Manifest> {
        let raw = load(&self.db.catalog(seq), MANIFEST_SIZE as u64)?;
        let m = signed(
            &raw,
            &self.public,
            if current { Some(now()?) } else { None },
        )?;
        if m.sequence != seq {
            return Err("Wrong release sequence".into());
        }
        Ok(m)
    }
    fn observe(&mut self, raw: &[u8], time: u64) -> Result<Manifest> {
        let m = signed(raw, &self.public, Some(time))?;
        let s = self.db.state;
        if s.pending != 0 {
            return Err("An update is already pending".into());
        }
        if m.sequence < s.highest || (m.sequence == BUNDLED && m.version != VERSION) {
            return Err("Older or inconsistent catalog rejected".into());
        }
        let path = self.db.catalog(m.sequence);
        if regular(&path)? {
            if load(&path, MANIFEST_SIZE as u64)? != raw {
                return Err("A signed sequence cannot be reused for a different release".into());
            }
        } else {
            save(&path, raw)?;
        }
        let status = if m.sequence == s.active {
            2
        } else if m.sequence == s.failed {
            5
        } else {
            3
        };
        self.db.write(State {
            status,
            highest: m.sequence,
            ..s
        })?;
        Ok(m)
    }
    fn stage(&mut self, m: &Manifest, bytes: &[u8]) -> Result<()> {
        let s = self.db.state;
        if m.sequence <= s.active
            || m.sequence != s.highest
            || s.pending != 0
            || self.read_catalog(m.sequence, true)? != *m
        {
            return Err("Expected a newer, verified release with no pending trial".into());
        }
        payload(m, bytes)?;
        save(&self.db.image(m.sequence), bytes)?;
        self.db.write(State {
            status: 4,
            pending: m.sequence,
            ..s
        })?;
        println!(
            "Staged {} (sequence {}) for the next start",
            m.version, m.sequence
        );
        Ok(())
    }
    fn image(&self, seq: u64, pending: bool) -> Result<PathBuf> {
        let m = self.read_catalog(seq, pending)?;
        let path = self.db.image(seq);
        payload(&m, &load(&path, m.length)?)?;
        Ok(path)
    }
    fn check(&mut self) -> Result<()> {
        let raw = download(FEED, MANIFEST_SIZE as u64)?;
        let m = self.observe(&raw, now()?)?;
        println!(
            "Verified preview {} (sequence {}, {} bytes)",
            m.version, m.sequence, m.length
        );
        Ok(())
    }
    fn prepare(&mut self) -> Result<()> {
        let s = self.db.state;
        if s.status != 3 || s.highest <= s.active || s.highest == s.failed {
            return Err("Check for updates first. No available release.".into());
        }
        let m = self.read_catalog(s.highest, true)?;
        // The signed version is a canonical numeric triplet. The server
        // cannot supply a path or switch the target after consent.
        let url = format!("{RELEASES}/v{0}/LumaOS-{0}-Desktop-arm64.elf", m.version);
        let bytes = download(&url, m.length)?;
        self.stage(&m, &bytes)
    }
    fn automatic(&self) -> Result<Option<u64>> {
        let path = self.db.dir.join("auto");
        if !regular(&path)? {
            return Ok(None);
        }
        let raw = load(&path, 8)?;
        Ok(Some(u64::from_le_bytes(
            raw.try_into().map_err(|_| "Invalid check preference")?,
        )))
    }
    fn online(&mut self, prepare: bool) -> Result<()> {
        if self.db.state.pending != 0 {
            return Err("Trial pending. Start LumaOS first.".into());
        }
        if self.automatic()?.is_some() {
            save(&self.db.dir.join("auto"), &now()?.to_le_bytes())?;
        }
        let r = if prepare {
            self.prepare()
        } else {
            self.check()
        };
        if r.is_err() {
            self.db.write(State {
                status: 6,
                ..self.db.state
            })?;
        }
        r
    }
    fn deferred_check(&mut self, prepare: bool) -> Result<()> {
        // A failed check is displayed in System on the next launch.
        // Do not open the launch troubleshooting guide on an offline Mac.
        if let Err(e) = self.online(prepare) {
            if self.db.state.status != 6 {
                return Err(e);
            }
            eprintln!("Luma Update  {e}");
        }
        Ok(())
    }
    fn on_quit(&mut self, code: i32) -> Result<()> {
        match code {
            81 | 82 => self.deferred_check(code == 82),
            0 => {
                if let Some(last) = self.automatic()? {
                    if now()?.saturating_sub(last) >= 86400 && self.db.state.pending == 0 {
                        self.deferred_check(false)?;
                    }
                }
                Ok(())
            }
            _ => Err(format!("Desktop stopped with code {code}").into()),
        }
    }
    fn status(&self) -> Result<()> {
        let s = self.db.state;
        let version = if s.active == BUNDLED {
            VERSION.to_owned()
        } else {
            self.read_catalog(s.active, false)?.version
        };
        let label = match s.status {
            1 => "unchecked",
            2 => "current at last check",
            3 => "available",
            4 => "staged",
            5 => "recovered",
            6 => "check failed",
            8 => "updated",
            _ => unreachable!(),
        };
        println!("LumaOS {version} · preview · {label}\nactive={} highest={} staged={} failed={} auto={}",s.active,s.highest,s.pending,s.failed,self.automatic()?.is_some());
        if s.highest > s.active {
            if let Ok(m) = self.read_catalog(s.highest, false) {
                println!(
                    "Preview {} · {} bytes · expires {}",
                    m.version, m.length, m.expires
                );
            }
        }
        Ok(())
    }

    fn session(&mut self, command: &mut Command, builtin: &Path) -> Result<()> {
        let s = self.db.state;
        let stable = if s.active == BUNDLED {
            builtin.to_owned()
        } else {
            if !regular(&self.db.disk())? {
                return Err("Missing active user disk".into());
            }
            self.image(s.active, false)?
        };
        if s.pending != 0 {
            let guard = self.db.lock_disk()?;
            let result = self.trial(command);
            match result {
                Ok(Some(code)) => {
                    drop(guard);
                    return self.on_quit(code);
                }
                Ok(None) => return self.db.cancel(),
                Err(e) => {
                    // A failure after the durable commit must never silently
                    // discard changes made by the new session.
                    if State::read(&self.db.dir)?.pending == 0 {
                        return Err(e);
                    }
                    eprintln!("Restoring last working desktop ({e})");
                    self.db.restore()?;
                }
            }
        }
        let status = command
            .env("LUMA_SERVICE", self.db.state.status.to_string())
            .env("LUMA_BOOT_IMAGE", stable)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .status()?;
        self.on_quit(status.code().ok_or("Desktop interrupted")?)
    }
    fn trial(&mut self, command: &mut Command) -> Result<Option<i32>> {
        let candidate = self.image(self.db.state.pending, true)?;
        self.db.begin()?;
        let mut child = command
            .env("LUMA_SERVICE", "7")
            .env("LUMA_BOOT_IMAGE", candidate)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut output = BufReader::new(child.stdout.take().unwrap());
        // Until READY there is no guest or app output on this pipe. The
        // bridge controls boot timeouts, except during human authentication.
        let result = (|| -> Result<bool> {
            for line in (&mut output).lines() {
                if line? == "LUMA.TRIAL.READY" {
                    self.db.commit()?;
                    child
                        .stdin
                        .take()
                        .ok_or("No commit pipe")?
                        .write_all(b"Y")?;
                    std::io::copy(&mut output, &mut std::io::sink())?;
                    return Ok(true);
                }
            }
            Ok(false)
        })();
        // Closing the pipe cancels the bridge before input is enabled.
        drop(child.stdin.take());
        drop(output);
        let status = child.wait()?;
        let ready = result?;
        let code = status.code().ok_or("Trial interrupted")?;
        if ready {
            Ok(Some(code))
        } else if code == 0 {
            Ok(None)
        } else {
            Err("Trial did not reach a healthy desktop".into())
        }
    }
}

pub fn launch(command: &mut Command, builtin: &Path) -> std::result::Result<(), String> {
    Service::open()
        .and_then(|mut s| s.session(command, builtin))
        .map_err(|e| e.to_string())
}
pub fn cli(args: &[std::ffi::OsString]) -> Result<()> {
    let Some(action) = args.first().and_then(|s| s.to_str()) else {
        return Err(HELP.into());
    };
    if matches!(action, "verify" | "verify-app" | "install") && args.len() == 3 {
        let raw = load(Path::new(&args[1]), MANIFEST_SIZE as u64)?;
        let target = if action == "verify-app" {
            "mac-app-arm64"
        } else {
            TARGET
        };
        let m = manifest::verify(&raw, PUBLIC, target, Some(now()?))?;
        let data = load(Path::new(&args[2]), m.length)?;
        if target == TARGET {
            payload(&m, &data)?;
        } else if !m.matches(&data) {
            return Err("Archive digest mismatch".into());
        }
        if action == "install" {
            let mut s = Service::open()?;
            s.observe(&raw, now()?)?;
            s.stage(&m, &data)?;
        }
        println!("Verified {target} {} (sequence {})", m.version, m.sequence);
        return Ok(());
    }
    if args.len() != 1 {
        return Err(HELP.into());
    }
    let mut s = Service::open()?;
    match action {
        "status" => (),
        "check" => s.online(false)?,
        "prepare" => s.online(true)?,
        "auto-on" => save(&s.db.dir.join("auto"), &0u64.to_le_bytes())?,
        "auto-off" => store::remove(&s.db.dir.join("auto"))?,
        _ => return Err(HELP.into()),
    }
    s.status()
}
