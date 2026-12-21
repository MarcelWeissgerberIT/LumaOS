//! All state changes take place while the launcher owns service.lock.
//! The high-water mark travels with the install journal, never with LumaFS.
use super::{ed25519, Result, BUNDLED};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub fn directory(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(path)?;
    }
    let m = path.symlink_metadata()?;
    if !m.is_dir() || m.permissions().mode() & 0o022 != 0 {
        return Err("Expected a private LumaOS directory".into());
    }
    Ok(())
}

pub fn regular(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && m.nlink() == 1 => Ok(true),
        Ok(_) => Err("Expected a regular file without links".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub fn lock(path: &Path) -> Result<File> {
    regular(path)?;
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)?;
    f.try_lock()
        .map_err(|_| "A LumaOS session or update is already active")?;
    Ok(f)
}

pub fn load(path: &Path, max: u64) -> Result<Vec<u8>> {
    if !regular(path)? {
        return Err(format!("Missing file {}", path.display()).into());
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err("File exceeds its size limit".into());
    }
    Ok(bytes)
}

pub fn sync(dir: &Path) -> Result<()> {
    File::open(dir)?.sync_all()?;
    Ok(())
}

pub fn remove(path: &Path) -> Result<()> {
    if regular(path)? {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn save(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().ok_or("Missing destination directory")?;
    let tmp = dir.join(".writing");
    remove(&tmp)?;
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    regular(path)?;
    fs::rename(tmp, path)?;
    sync(dir)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Phase {
    Idle = 0,
    Testing = 1,
    Switching = 2,
    First = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub active: u64,
    pub highest: u64,
    pub pending: u64,
    pub failed: u64,
    pub phase: Phase,
    pub status: u64,
}

impl State {
    fn initial() -> Self {
        Self {
            active: BUNDLED,
            highest: BUNDLED,
            pending: 0,
            failed: 0,
            phase: Phase::Idle,
            status: 1,
        }
    }
    fn decode(data: &[u8]) -> Result<Self> {
        if data.len() != 120
            || &data[..8] != b"LUMAUP01"
            || ed25519::sha512(&data[..56]) != data[56..]
        {
            return Err(
                "Invalid update journal. Keep the disk and restore its matching backup.".into(),
            );
        }
        let word = |i: usize| u64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap());
        let phase = match word(5) {
            0 => Phase::Idle,
            1 => Phase::Testing,
            2 => Phase::Switching,
            3 => Phase::First,
            _ => return Err("Unknown update phase".into()),
        };
        let s = Self {
            active: word(1),
            highest: word(2),
            pending: word(3),
            failed: word(4),
            phase,
            status: word(6),
        };
        if s.active < 1000 // first supported desktop journal
            || s.highest < s.active
            || s.failed > s.highest
            || (s.pending != 0 && (s.pending != s.highest || s.pending <= s.active))
            || (s.phase != Phase::Idle && s.pending == 0)
            || !matches!(s.status, 1..=6 | 8)
        {
            return Err("Inconsistent update journal".into());
        }
        Ok(s)
    }
    pub fn write(&self, dir: &Path) -> Result<()> {
        let mut bytes = b"LUMAUP01".to_vec();
        for n in [
            self.active,
            self.highest,
            self.pending,
            self.failed,
            self.phase as u64,
            self.status,
        ] {
            bytes.extend_from_slice(&n.to_le_bytes());
        }
        bytes.extend_from_slice(&ed25519::sha512(&bytes));
        Self::decode(&bytes)?;
        save(&dir.join("state"), &bytes)
    }
    pub fn read(dir: &Path) -> Result<Self> {
        let file = dir.join("state");
        if regular(&file)? {
            Self::decode(&load(&file, 120)?)
        } else {
            Ok(Self::initial())
        }
    }
}

pub struct Store {
    pub dir: PathBuf,
    pub home: PathBuf,
    pub state: State,
    _service: File,
}

impl Store {
    pub fn open(home: &Path) -> Result<Self> {
        directory(home)?;
        let dir = home.join("Updates");
        directory(&dir)?;
        let service = lock(&dir.join("service.lock"))?;
        let state = State::read(&dir)?;
        let mut store = Self {
            dir,
            home: home.to_owned(),
            state,
            _service: service,
        };
        if state.phase != Phase::Idle {
            let _guard = store.lock_disk()?;
            store.restore()?;
        }
        // An explicitly replaced Finder app supplies its own signed kernel.
        // Complete any interrupted old trial *first*. Preserve the high-water
        // mark and any staged image newer than this app. Never swap disks
        // just because the user installed a newer launcher.
        let old = store.state;
        if old.active < BUNDLED {
            let _guard = store.lock_disk()?;
            let newer = old.highest > BUNDLED;
            store.write(State {
                active: BUNDLED,
                highest: old.highest.max(BUNDLED),
                pending: if old.pending > BUNDLED {
                    old.pending
                } else {
                    0
                },
                status: if newer || old.status == 5 {
                    old.status
                } else {
                    8
                },
                ..old
            })?;
        }
        Ok(store)
    }

    pub fn write(&mut self, s: State) -> Result<()> {
        s.write(&self.dir)?;
        self.state = s;
        Ok(())
    }
    pub fn image(&self, seq: u64) -> PathBuf {
        self.dir.join(format!("system-{seq}.elf"))
    }
    pub fn catalog(&self, seq: u64) -> PathBuf {
        self.dir.join(format!("release-{seq}.luma"))
    }
    pub fn disk(&self) -> PathBuf {
        self.home.join("LumaFS-0.6.img")
    }
    pub fn trial(&self) -> PathBuf {
        self.dir.join("trial.img")
    }
    fn backup(&self) -> PathBuf {
        self.dir.join(format!("before-{}.img", self.state.pending))
    }
    pub fn lock_disk(&self) -> Result<File> {
        lock(&self.disk().with_extension("lock"))
    }

    // Hold the original disk lock from before cloning until the trial VM
    // exits. The Python bridge holds a separate flock on trial.lock.
    pub fn begin(&mut self) -> Result<()> {
        let _trial = lock(&self.trial().with_extension("lock"))?;
        if self.state.phase != Phase::Idle || self.state.pending == 0 || regular(&self.backup())? {
            return Err("No clean trial slot available".into());
        }
        let disk = self.disk();
        let trial = self.trial();
        let exists = regular(&disk)?;
        if self.state.active > BUNDLED && !exists {
            return Err("Active LumaFS volume missing".into());
        }
        self.write(State {
            phase: Phase::Testing,
            ..self.state
        })?;
        remove(&trial)?;
        if exists {
            let size = disk.metadata()?.len();
            if fs::copy(&disk, &trial)? != size {
                return Err("Incomplete trial volume".into());
            }
            fs::set_permissions(&trial, fs::Permissions::from_mode(0o600))?;
            File::open(trial)?.sync_all()?;
        }
        sync(&self.dir)
    }

    // Only the guest waiting at its first fully drawn desktop can request
    // commit. A durable phase record precedes each destructive rename.
    pub fn commit(&mut self) -> Result<()> {
        if self.state.phase != Phase::Testing
            || !regular(&self.trial())?
            || regular(&self.backup())?
        {
            return Err("Inconsistent trial files".into());
        }
        File::open(self.trial())?.sync_all()?;
        let existing = regular(&self.disk())?;
        self.write(State {
            phase: if existing {
                Phase::Switching
            } else {
                Phase::First
            },
            ..self.state
        })?;
        if existing {
            fs::rename(self.disk(), self.backup())?;
            self.sync_pair()?;
        }
        fs::rename(self.trial(), self.disk())?;
        self.sync_pair()?;
        self.write(State {
            active: self.state.pending,
            pending: 0,
            phase: Phase::Idle,
            status: 8,
            ..self.state
        })
    }
    fn sync_pair(&self) -> Result<()> {
        sync(&self.home)?;
        sync(&self.dir)
    }
    pub fn restore(&mut self) -> Result<()> {
        let _trial = lock(&self.trial().with_extension("lock"))?;
        let s = State::read(&self.dir)?;
        self.state = s;
        if s.pending == 0 {
            return Ok(());
        }
        let disk = regular(&self.disk())?;
        let trial = regular(&self.trial())?;
        let backup = regular(&self.backup())?;
        match (s.phase, disk, trial, backup) {
            (Phase::Switching, true, true, false) => {}
            (Phase::Switching, true, false, true) | (Phase::Switching, false, true, true) => {
                if disk {
                    fs::rename(self.disk(), self.trial())?;
                    self.sync_pair()?;
                }
                fs::rename(self.backup(), self.disk())?;
                self.sync_pair()?;
            }
            (Phase::First, true, false, false) => {
                fs::rename(self.disk(), self.trial())?;
                self.sync_pair()?;
            }
            (Phase::First, false, true, false) | (Phase::Testing, _, _, false) => {}
            (Phase::Idle, _, false, _) => {}
            _ => return Err("Ambiguous recovery volumes. No files replaced.".into()),
        }
        // Keep the unconfirmed image until the original name and the idle
        // journal are durable so recovery remains idempotent after a crash.
        self.write(State {
            pending: 0,
            failed: s.pending,
            phase: Phase::Idle,
            status: 5,
            ..s
        })?;
        remove(&self.trial())
    }

    pub fn cancel(&mut self) -> Result<()> {
        if self.state.phase != Phase::Testing {
            return Err("Trial was not running".into());
        }
        remove(&self.trial())?;
        self.write(State {
            phase: Phase::Idle,
            ..self.state
        })
    }
}
