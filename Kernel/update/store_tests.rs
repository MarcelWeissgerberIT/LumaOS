//! Reopen disposable installations at the boundaries of durable state changes.
//! The interrupted cases leave the real journal and files on disk and drop all
//! handles. Recovery runs through Store::open just as on the next launch.
use super::{
    store::{self, Phase, State, Store},
    BUNDLED,
};
use std::fs::{self, DirBuilder};
use std::os::unix::fs::{symlink, DirBuilderExt, MetadataExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const NEXT: u64 = BUNDLED + 1;
const ORIGINAL: &[u8] = b"original user volume\0\x01";
const CANDIDATE: &[u8] = b"unconfirmed trial\0\x02";

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        loop {
            let seq = ID.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("luma-store-{}-{seq}", std::process::id()));
            match DirBuilder::new().mode(0o700).create(&dir) {
                Ok(()) => return Self(dir),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("Cannot create test directory {e}"),
            }
        }
    }

    fn open(&self) -> Store {
        Store::open(&self.0).unwrap()
    }

    fn pending(&self, original: bool) -> Store {
        let mut s = self.open();
        if original {
            fs::write(s.disk(), ORIGINAL).unwrap();
        }
        s.write(State {
            highest: NEXT,
            pending: NEXT,
            status: 4,
            ..s.state
        })
        .unwrap();
        s
    }

    fn check_recovery(&self, original: bool) {
        for _ in 0..2 {
            let s = self.open();
            assert_eq!(
                s.state,
                State {
                    active: BUNDLED,
                    highest: NEXT,
                    pending: 0,
                    failed: NEXT,
                    phase: Phase::Idle,
                    status: 5,
                }
            );
            assert_eq!(s.disk().exists(), original);
            if original {
                assert_eq!(fs::read(s.disk()).unwrap(), ORIGINAL);
            }
            assert!(!s.trial().exists());
            assert!(!backup(&s).exists());
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn backup(s: &Store) -> PathBuf {
    s.dir.join(format!("before-{NEXT}.img"))
}

#[test]
fn crash_while_copying_or_running_the_trial() {
    for original in [false, true] {
        for step in 0..3 {
            let home = Home::new();
            {
                let mut s = home.pending(original);
                let _disk = s.lock_disk().unwrap();
                if step == 0 {
                    s.write(State {
                        phase: Phase::Testing,
                        ..s.state
                    })
                    .unwrap();
                } else {
                    s.begin().unwrap();
                    if step == 2 {
                        fs::write(s.trial(), CANDIDATE).unwrap();
                    }
                }
                // A partially written journal is never selected on restart.
                fs::write(s.dir.join(".writing"), b"LUMAUP").unwrap();
            }
            home.check_recovery(original);
        }
    }
}

#[test]
fn crash_at_each_rename_during_install_and_recovery() {
    for step in 0..=4 {
        let home = Home::new();
        {
            let mut s = home.pending(true);
            let _disk = s.lock_disk().unwrap();
            s.begin().unwrap();
            fs::write(s.trial(), CANDIDATE).unwrap();
            s.write(State {
                phase: Phase::Switching,
                ..s.state
            })
            .unwrap();
            let paths = [
                (s.disk(), backup(&s)),
                (s.trial(), s.disk()),
                (s.disk(), s.trial()),
                (backup(&s), s.disk()),
            ];
            for (from, to) in paths.into_iter().take(step) {
                fs::rename(from, to).unwrap();
            }
        }
        home.check_recovery(true);
    }
}

#[test]
fn crash_before_or_after_first_volume_rename() {
    for step in 0..=2 {
        let home = Home::new();
        {
            let mut s = home.pending(false);
            let _disk = s.lock_disk().unwrap();
            s.begin().unwrap();
            assert!(!s.trial().exists());
            fs::write(s.trial(), CANDIDATE).unwrap();
            s.write(State {
                phase: Phase::First,
                ..s.state
            })
            .unwrap();
            if step >= 1 {
                fs::rename(s.trial(), s.disk()).unwrap();
            }
            if step >= 2 {
                fs::rename(s.disk(), s.trial()).unwrap();
            }
        }
        home.check_recovery(false);
    }
}

#[test]
fn normal_shutdown_allows_retry_and_commit_preserves_previous_volume() {
    for original in [false, true] {
        let home = Home::new();
        let initial;
        {
            let mut s = home.pending(original);
            let _disk = s.lock_disk().unwrap();
            initial = s.state;
            s.begin().unwrap();
            if original {
                assert_eq!(fs::read(s.trial()).unwrap(), ORIGINAL);
                assert_ne!(
                    s.trial().metadata().unwrap().ino(),
                    s.disk().metadata().unwrap().ino()
                );
            }
            fs::write(s.trial(), CANDIDATE).unwrap();
            s.cancel().unwrap();
            assert_eq!(s.state, initial);
            assert!(!s.trial().exists());
            assert!(s.cancel().is_err());
            assert!(s.commit().is_err());
        }
        {
            let mut s = home.open();
            let _disk = s.lock_disk().unwrap();
            assert_eq!(s.state, initial);
            s.begin().unwrap();
            assert!(s.begin().is_err());
            if original {
                assert_eq!(fs::read(s.trial()).unwrap(), ORIGINAL);
            } else {
                assert!(s.commit().is_err());
            }
            fs::write(s.trial(), CANDIDATE).unwrap();
            s.commit().unwrap();
            assert!(s.commit().is_err());
            assert!(s.begin().is_err());
        }
        let s = home.open();
        assert_eq!(
            s.state,
            State {
                active: NEXT,
                pending: 0,
                status: 8,
                ..initial
            }
        );
        assert_eq!(fs::read(s.disk()).unwrap(), CANDIDATE);
        assert!(!s.trial().exists());
        assert_eq!(backup(&s).exists(), original);
        if original {
            assert_eq!(fs::read(backup(&s)).unwrap(), ORIGINAL);
        }
    }
}

#[test]
fn concurrent_launch_or_recovery_waits_for_exclusive_access() {
    let home = Home::new();
    let mut s = home.pending(true);
    assert!(Store::open(&home.0).is_err());
    let disk = s.lock_disk().unwrap();
    assert!(s.lock_disk().is_err());
    let trial_path = s.trial().with_extension("lock");
    let trial = store::lock(&trial_path).unwrap();
    assert!(s.begin().is_err());
    assert_eq!(s.state.phase, Phase::Idle);
    drop(trial);
    s.begin().unwrap();
    let trial = store::lock(&trial_path).unwrap();
    drop(s);
    assert!(Store::open(&home.0).is_err());
    drop(disk);
    assert!(Store::open(&home.0).is_err());
    drop(trial);
    home.check_recovery(true);
}

#[test]
fn corrupt_or_inconsistent_journal_stops_launch() {
    let home = Home::new();
    let s = home.pending(true);
    let path = s.dir.join("state");
    let bytes = fs::read(&path).unwrap();
    let disk = s.disk();
    for invalid in [
        State {
            active: 999,
            ..s.state
        },
        State {
            pending: 0,
            phase: Phase::Testing,
            ..s.state
        },
        State {
            highest: NEXT + 1,
            ..s.state
        },
        State {
            pending: BUNDLED,
            ..s.state
        },
        State {
            failed: NEXT + 1,
            ..s.state
        },
    ] {
        assert!(invalid.write(&s.dir).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    drop(s);
    for offset in [0, 8, 24, 40, bytes.len() - 1] {
        let mut corrupt = bytes.clone();
        corrupt[offset] ^= 1;
        fs::write(&path, corrupt).unwrap();
        assert!(Store::open(&home.0).is_err());
    }
    fs::write(&path, &bytes[..bytes.len() - 1]).unwrap();
    assert!(Store::open(&home.0).is_err());
    fs::write(&path, [bytes.as_slice(), &[0u8]].concat()).unwrap();
    assert!(Store::open(&home.0).is_err());
    assert_eq!(fs::read(disk).unwrap(), ORIGINAL);
}

#[test]
fn linked_files_and_existing_backup_block_trial_without_replacing_data() {
    let home = Home::new();
    let mut s = home.pending(true);
    let _disk = s.lock_disk().unwrap();
    fs::write(backup(&s), b"keep").unwrap();
    assert!(s.begin().is_err());
    assert_eq!(fs::read(backup(&s)).unwrap(), b"keep");
    fs::remove_file(backup(&s)).unwrap();
    fs::hard_link(s.disk(), s.trial()).unwrap();
    assert!(s.begin().is_err());
    fs::remove_file(s.trial()).unwrap();
    s.begin().unwrap();
    fs::remove_file(s.trial()).unwrap();
    symlink(s.disk(), s.trial()).unwrap();
    assert!(s.commit().is_err());
    assert_eq!(fs::read(s.disk()).unwrap(), ORIGINAL);
    drop(s);
    drop(_disk);
    assert!(Store::open(&home.0).is_err());
}

#[test]
fn ambiguous_disk_layout_never_activates_or_removes_an_unknown_volume() {
    // All three files in Switching, or a disk and a trial in First, are
    // impossible at any of the valid rename boundaries exercised above.
    for (phase, disk, trial, saved) in [
        (Phase::Switching, true, false, false),
        (Phase::Switching, false, true, false),
        (Phase::Switching, true, true, true),
        (Phase::First, true, true, false),
    ] {
        let home = Home::new();
        let s = home.pending(false);
        let files = [
            (s.disk(), disk.then_some(CANDIDATE)),
            (s.trial(), trial.then_some(b"other".as_slice())),
            (backup(&s), saved.then_some(ORIGINAL)),
        ];
        for (path, data) in &files {
            if let Some(bytes) = data {
                fs::write(path, bytes).unwrap();
            }
        }
        let state = State { phase, ..s.state };
        let dir = s.dir.clone();
        state.write(&dir).unwrap();
        drop(s);
        assert!(
            Store::open(&home.0).is_err(),
            "{phase:?} {disk} {trial} {saved}"
        );
        assert_eq!(State::read(&dir).unwrap(), state);
        for (path, data) in files {
            if let Some(bytes) = data {
                assert_eq!(fs::read(path).unwrap(), bytes);
            } else {
                assert!(!path.try_exists().unwrap());
            }
        }
    }
}

#[test]
fn second_update_recovers_the_first_successful_release_and_its_backup() {
    let home = Home::new();
    {
        let mut s = home.pending(true);
        let _disk = s.lock_disk().unwrap();
        s.begin().unwrap();
        fs::write(s.trial(), CANDIDATE).unwrap();
        s.commit().unwrap();
        s.write(State {
            status: 4,
            pending: NEXT + 1,
            highest: NEXT + 1,
            ..s.state
        })
        .unwrap();
        s.begin().unwrap();
        fs::write(s.trial(), b"second trial").unwrap();
        s.write(State {
            phase: Phase::Switching,
            ..s.state
        })
        .unwrap();
        fs::rename(s.disk(), s.dir.join(format!("before-{}.img", NEXT + 1))).unwrap();
        fs::rename(s.trial(), s.disk()).unwrap();
    }
    let s = home.open();
    assert_eq!(s.state.active, NEXT);
    assert_eq!(s.state.highest, NEXT + 1);
    assert_eq!(s.state.failed, NEXT + 1);
    assert_eq!(fs::read(s.disk()).unwrap(), CANDIDATE);
    assert_eq!(fs::read(backup(&s)).unwrap(), ORIGINAL);
}

#[test]
fn crash_after_durable_rollback_leaves_orphaned_trial_inactive() {
    for original in [true, false] {
        let home = Home::new();
        {
            let mut s = home.pending(original);
            let _disk = s.lock_disk().unwrap();
            s.begin().unwrap();
            fs::write(s.trial(), CANDIDATE).unwrap();
            // The original has its final name and the recovery journal was
            // published. Power is lost before the unconfirmed file is removed.
            s.write(State {
                phase: Phase::Idle,
                pending: 0,
                failed: NEXT,
                status: 5,
                ..s.state
            })
            .unwrap();
        }
        let mut s = home.open();
        assert_eq!(s.state.active, BUNDLED);
        assert_eq!(s.state.failed, NEXT);
        assert_eq!(s.disk().exists(), original);
        let _disk = s.lock_disk().unwrap();
        s.write(State {
            status: 4,
            pending: NEXT + 1,
            highest: NEXT + 1,
            ..s.state
        })
        .unwrap();
        s.begin().unwrap();
        if original {
            assert_eq!(fs::read(s.trial()).unwrap(), ORIGINAL);
            assert_eq!(fs::read(s.disk()).unwrap(), ORIGINAL);
        } else {
            assert!(!s.disk().exists() && !s.trial().exists());
        }
    }
}

#[test]
fn replacing_previous_app_recovers_first_and_keeps_newer_staging() {
    for pending in [0, BUNDLED, NEXT] {
        let home = Home::new();
        let mut s = home.open();
        fs::write(s.disk(), ORIGINAL).unwrap();
        s.write(State {
            active: 1000,
            highest: pending.max(1000),
            pending,
            status: if pending == 0 { 1 } else { 4 },
            ..s.state
        })
        .unwrap();
        drop(s);
        let s = home.open();
        assert_eq!(s.state.active, BUNDLED);
        assert_eq!(s.state.highest, pending.max(BUNDLED));
        assert_eq!(s.state.pending, if pending == NEXT { NEXT } else { 0 });
        assert_eq!(fs::read(s.disk()).unwrap(), ORIGINAL);
    }
    let home = Home::new();
    let mut s = home.open();
    fs::write(s.disk(), ORIGINAL).unwrap();
    s.write(State {
        active: 1000,
        highest: BUNDLED,
        pending: BUNDLED,
        status: 4,
        ..s.state
    })
    .unwrap();
    s.begin().unwrap();
    fs::write(s.trial(), CANDIDATE).unwrap();
    drop(s);
    let s = home.open();
    assert_eq!(s.state.active, BUNDLED);
    assert_eq!(s.state.status, 5);
    assert_eq!(fs::read(s.disk()).unwrap(), ORIGINAL);
    assert!(!s.trial().exists());
}
