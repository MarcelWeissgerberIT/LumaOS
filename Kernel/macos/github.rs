//! Explicit host-only GitHub transfer for the signed Finder app. No checkout,
//! guest-supplied URL, credentials in arguments, or use of local working trees.
//! A pull imports a snapshot into a NEW guest folder. It never merges in place.
//! Push accepts only Luma Code's generated bundle names, on main, without force.
use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{IsTerminal, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const HELP: &str = "LumaOS --github pull OWNER/REPO PROJECT
LumaOS --github push OWNER/REPO BUNDLE
Close the desktop first. Uses macOS Git and Keychain over HTTPS.
Pull creates a new local project from main. Push publishes a Luma Code
bundle (e.g. Repo2.bundle) to main. No force pushes or automatic sync.";
const STRIDE: usize = 4224;
const MAX_BUNDLE: u64 = 2 << 20;
const MAIN: &str = "refs/heads/main";
const UPSTREAM: &str = "refs/luma/upstream";
const INCOMING: &str = "refs/luma/incoming";

enum Remote {
    Github(String),
    #[cfg(test)]
    Local(PathBuf),
}

impl Remote {
    fn github(repo: &str) -> Result<Self> {
        let (owner, name) = repo.split_once('/').ok_or(HELP)?;
        if !valid_name(owner, 39)
            || owner.contains(['.', '_'])
            || owner.contains("--")
            || owner.ends_with('-')
            || !valid_name(name, 100)
            || name.to_ascii_lowercase().ends_with(".git")
        {
            return Err("Supply OWNER/REPO without a URL, credentials or .git suffix".into());
        }
        Ok(Self::Github(format!("https://github.com/{repo}.git")))
    }
    fn url(&self) -> Result<&str> {
        match self {
            Self::Github(url) => Ok(url),
            #[cfg(test)]
            Self::Local(path) => path.to_str().ok_or("Non-UTF8 test path".into()),
        }
    }
}

fn valid_name(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.ends_with('.')
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}

fn bundle_name(name: &str) -> bool {
    fn number(s: &str, max: u8) -> bool {
        !s.starts_with('0')
            && s.bytes().all(|c| c.is_ascii_digit())
            && s.parse::<u8>().is_ok_and(|n| n <= max)
    }
    let Some(stem) = name.strip_suffix(".bundle") else {
        return false;
    };
    if let Some(n) = stem.strip_prefix("Repo") {
        return number(n, 32);
    }
    stem.strip_prefix('R')
        .and_then(|s| s.split_once('-'))
        .is_some_and(|(k, n)| number(k, 41) && number(n, 32))
}

fn oid(hex: &str) -> Result<[u8; 20]> {
    if hex.len() != 40 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Expected a Git SHA-1 object ID".into());
    }
    let mut raw = [0; 20];
    for (i, dst) in raw.iter_mut().enumerate() {
        *dst = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)?;
    }
    if raw == [0; 20] {
        return Err("Missing Git object ID".into());
    }
    Ok(raw)
}

// All mutable state, including unencrypted project bytes, is short-lived.
// Create the directory atomically with a private mode before launching Git.
struct Temp(PathBuf);

impl Temp {
    fn create() -> Result<Self> {
        let mut random = [0u8; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let name = format!("luma-code-{:032x}", u128::from_ne_bytes(random));
        let path = env::temp_dir().canonicalize()?.join(name);
        DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Git runs in a newly initialized bare repository. Do not inherit URL rewrites,
// credential environment variables, object alternates, hooks or remote settings.
struct Repo {
    tmp: Temp,
}

impl Repo {
    fn new() -> Result<Self> {
        let repo = Self {
            tmp: Temp::create()?,
        };
        repo.git(
            &[
                "init",
                "--quiet",
                "--bare",
                "--template=",
                "--initial-branch=main",
            ],
            0,
        )?;
        Ok(repo)
    }

    fn command(&self, remote: Option<&Remote>) -> Command {
        let protocol = match remote {
            None => "",
            Some(Remote::Github(_)) => "https",
            #[cfg(test)]
            Some(Remote::Local(_)) => "file",
        };
        let mut cmd = Command::new("/usr/bin/git");
        cmd.current_dir(&self.tmp.0)
            .env_clear()
            .env("HOME", &self.tmp.0)
            .env("TMPDIR", &self.tmp.0)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", protocol)
            .env("GIT_CEILING_DIRECTORIES", self.tmp.0.parent().unwrap())
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "gc.auto=0",
                "-c",
                "transfer.fsckObjects=true",
                "-c",
                "http.followRedirects=false",
                "-c",
                "http.sslVerify=true",
                "-c",
                "http.lowSpeedLimit=1",
                "-c",
                "http.lowSpeedTime=30",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(Remote::Github(_)) = remote {
            cmd.args(["-c", "credential.helper=osxkeychain"]);
        }
        cmd
    }

    fn execute(&self, remote: Option<&Remote>, args: &[&str], max: u64) -> Result<Vec<u8>> {
        let mut child = self.command(remote).args(args).spawn()?;
        let mut data = Vec::new();
        let result = child
            .stdout
            .take()
            .unwrap()
            .take(max + 1)
            .read_to_end(&mut data);
        if result.is_err() || data.len() as u64 > max {
            let _ = child.kill();
        }
        let status = child.wait()?;
        result?;
        if data.len() as u64 > max {
            return Err("Git object or response too large".into());
        }
        if !status.success() {
            let reason = match args[0] {
                "fetch" | "ls-remote" => {
                    "Cannot read main. Check the repository and macOS Keychain access"
                }
                "push" => "Push rejected. Check permissions and the latest main revision",
                "merge-base" => "Divergent history. Pull main into a new project first",
                "bundle" => "Invalid Git bundle or missing base revision",
                _ => "Invalid or unsupported Git data",
            };
            return Err(reason.into());
        }
        Ok(data)
    }

    fn git(&self, args: &[&str], max: u64) -> Result<Vec<u8>> {
        self.execute(None, args, max)
    }

    // Only the remote head is needed for a pull. Up to 32 commits can
    // separate a previously imported base from an already published tip.
    fn fetch(&self, remote: &Remote, depth: u8) -> Result<String> {
        self.execute(
            Some(remote),
            &[
                "fetch",
                "--quiet",
                "--no-tags",
                "--no-recurse-submodules",
                "--no-write-fetch-head",
                "--filter=blob:limit=4097",
                &format!("--depth={depth}"),
                "--",
                remote.url()?,
                &format!("{MAIN}:{UPSTREAM}"),
            ],
            0,
        )?;
        let value = String::from_utf8(self.git(&["rev-parse", "--verify", UPSTREAM], 41)?)?;
        let hash = value.trim_end();
        oid(hash)?;
        Ok(hash.into())
    }

    // Do not materialize Git paths on the host. Read raw names and modes
    // before addressing the corresponding blobs only by validated object ID.
    fn snapshot(&self, head: &str) -> Result<Vec<u8>> {
        let id = oid(head)?;
        let tree = self.git(&["ls-tree", "-z", head], 8 * 80)?;
        let entries = tree
            .strip_suffix(&[0])
            .ok_or("Missing project tree")?
            .split(|c| *c == 0)
            .collect::<Vec<_>>();
        if !(1..=8).contains(&entries.len()) {
            return Err("Expected one to eight files in the repository root".into());
        }
        let mut archive = vec![0; 64 + STRIDE * entries.len()];
        archive[..8].copy_from_slice(b"LUMAPJ01");
        archive[8..16].copy_from_slice(&(entries.len() as u64).to_le_bytes());
        archive[16..36].copy_from_slice(&id);
        let mut names = Vec::new();
        for (i, entry) in entries.iter().enumerate() {
            let (meta, name) = std::str::from_utf8(entry)?
                .split_once('\t')
                .ok_or("Invalid tree")?;
            let hash = meta
                .strip_prefix("100644 blob ")
                .ok_or("Expected regular non-executable files only")?;
            oid(hash)?;
            if !valid_name(name, 15)
                || names
                    .iter()
                    .any(|other: &&str| name.eq_ignore_ascii_case(other))
            {
                return Err("Invalid, long or duplicate LumaFS file name".into());
            }
            names.push(name);
            let blob = self.git(&["cat-file", "blob", hash], 4096)?;
            if std::str::from_utf8(&blob)?
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
            {
                return Err("Project files must contain UTF-8 text".into());
            }
            let record = &mut archive[64 + i * STRIDE..][..STRIDE];
            record[16..24].copy_from_slice(&(blob.len() as u64).to_le_bytes());
            record[32..32 + name.len()].copy_from_slice(name.as_bytes());
            record[128..128 + blob.len()].copy_from_slice(&blob);
        }
        Ok(archive)
    }

    fn pull(&self, remote: &Remote) -> Result<Vec<u8>> {
        self.snapshot(&self.fetch(remote, 1)?)
    }

    fn push(&self, remote: &Remote, bundle: &Path) -> Result<()> {
        let info = bundle.symlink_metadata()?;
        if !info.is_file() || info.len() > MAX_BUNDLE {
            return Err("Expected a regular Luma Code bundle up to 2 MiB".into());
        }
        let data = fs::read(bundle)?;
        let head = bundle_head(&data)?;
        let path = bundle.to_str().ok_or("Invalid bundle path")?;
        let exists = !self
            .execute(
                Some(remote),
                &["ls-remote", "--refs", "--", remote.url()?, MAIN],
                80,
            )?
            .is_empty();
        if exists {
            self.fetch(remote, 33)?;
        }
        self.git(&["bundle", "verify", path], 4096)?;
        self.git(&["bundle", "unbundle", path], 256)?;
        self.git(&["update-ref", INCOMING, head], 0)?;
        if exists {
            self.git(&["merge-base", "--is-ancestor", UPSTREAM, INCOMING], 0)?;
        }
        let mut revs = vec!["rev-list", "--max-count=33", "--parents", INCOMING];
        if exists {
            revs.extend(["--not", UPSTREAM]);
        }
        let list = String::from_utf8(self.git(&revs, 33 * 82)?)?;
        if list.lines().count() > 32 {
            return Err("Too many unpublished revisions".into());
        }
        for row in list.lines() {
            let parts: Vec<_> = row.split(' ').collect();
            if parts.len() > 2 {
                return Err("Expected a linear Luma Code history".into());
            }
            self.snapshot(parts[0])?;
        }
        // The server checks its current head again during the push.
        self.execute(
            Some(remote),
            &[
                "push",
                "--quiet",
                "--recurse-submodules=no",
                "--",
                remote.url()?,
                &format!("{INCOMING}:{MAIN}"),
            ],
            0,
        )?;
        Ok(())
    }
}

fn bundle_head(data: &[u8]) -> Result<&str> {
    let end = data
        .iter()
        .take(1024)
        .zip(data.iter().skip(1))
        .position(|(a, b)| *a == b'\n' && *b == b'\n')
        .ok_or("Invalid bundle header")?;
    let header = std::str::from_utf8(&data[..end])?;
    let mut rows = header.split('\n');
    if rows.next() != Some("# v2 git bundle") {
        return Err("Expected a Git v2 bundle".into());
    }
    let mut row = rows.next().ok_or("Missing main")?;
    if let Some(base) = row.strip_prefix('-') {
        oid(base.split(' ').next().unwrap())?;
        row = rows.next().ok_or("Missing main")?;
    }
    let head = row
        .strip_suffix(" refs/heads/main")
        .ok_or("Expected main only")?;
    oid(head)?;
    if let Some(line) = rows.next() {
        if line.strip_suffix(" HEAD") != Some(head) || rows.next().is_some() {
            return Err("Unexpected additional bundle references".into());
        }
    }
    Ok(head)
}

fn transfer(kernel: &Path, remote: &Remote, action: &str, name: &str) -> Result<()> {
    match action {
        "push" if bundle_name(name) => (),
        "pull" if valid_name(name, 15) => (),
        _ => return Err(HELP.into()),
    }
    // Mirror launch.py data_directory(). A standalone copy of the binary
    // must never fall back to a source checkout's Kernel/data disk.
    let kernel = kernel.canonicalize()?;
    if !kernel.ends_with("Contents/Resources/Kernel")
        || !kernel
            .ancestors()
            .nth(3)
            .is_some_and(|app| app.extension() == Some("app".as_ref()))
    {
        return Err("Run the launcher in LumaOS.app".into());
    }
    let home = PathBuf::from(env::var_os("HOME").ok_or("Missing HOME")?);
    if !home.is_absolute()
        || !home
            .join("Library/Application Support/LumaOS/LumaFS-0.6.img")
            .is_file()
    {
        return Err("Set up LumaOS in Finder before transferring projects".into());
    }
    if !std::io::stdin().is_terminal() {
        return Err("Open an interactive terminal to unlock LumaFS".into());
    }
    #[cfg(signed_desktop)]
    super::update::verify_builtin(&kernel.join("build/kernel.elf"))?;
    let (qemu, python) = super::tools()?;
    let mut guest = Command::new(python);
    guest
        .current_dir(&kernel)
        .env("QEMU", qemu)
        .env_remove("LUMA_SERVICE")
        .env_remove("LUMA_BOOT_IMAGE")
        .args(super::PYTHON_FLAGS)
        .arg(kernel.join("launch.py"));
    let repo = Repo::new()?;
    let file = repo.tmp.0.join("exchange");
    if action == "push" {
        if !guest
            .args(["--export-file", name, "--to"])
            .arg(&file)
            .status()?
            .success()
        {
            return Err("LumaFS export failed".into());
        }
        repo.push(remote, &file)?;
        println!("Published {name} to main");
    } else {
        let archive = repo.pull(remote)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)?
            .write_all(&archive)?;
        if !guest
            .arg("--import-file")
            .arg(&file)
            .args(["--name", name, "--code-project"])
            .status()?
            .success()
        {
            return Err("LumaFS project import failed".into());
        }
        println!("Imported main as {name}");
    }
    Ok(())
}

pub fn cli(kernel: &Path, args: &[OsString]) -> Result<()> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        println!("{HELP}");
        return Ok(());
    }
    let [op, target, name] = args else {
        return Err(HELP.into());
    };
    let remote = Remote::github(target.to_str().ok_or(HELP)?)?;
    transfer(
        kernel,
        &remote,
        op.to_str().ok_or(HELP)?,
        name.to_str().ok_or(HELP)?,
    )
}

#[cfg(test)]
#[path = "github_tests.rs"]
mod tests;
