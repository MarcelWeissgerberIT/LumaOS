//! End-to-end policy checks with a temporary authority, never the release key.
use super::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
const KEY: [u8; 32] = [0x21; 32];

fn sandbox(test: impl FnOnce(&mut Service)) {
    static ID: AtomicU64 = AtomicU64::new(0);
    let path = std::env::temp_dir().join(format!(
        "luma-check-{}-{}",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let mut service = Service {
        db: Store::open(&path).unwrap(),
        public: ed25519::public_key(&KEY),
    };
    test(&mut service);
    drop(service);
    fs::remove_dir_all(path).unwrap()
}

fn kernel() -> Vec<u8> {
    let mut data = vec![0; 128];
    data[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    data[16..20].copy_from_slice(&[2, 0, 183, 0]);
    data
}

fn release(sequence: u64, data: &[u8]) -> Vec<u8> {
    manifest::sign(&KEY, TARGET, "0.10.13", sequence, 1, u64::MAX, data).unwrap()
}

#[test]
fn observed_floor_rejects_replay_even_after_crash() {
    sandbox(|s| {
        let img = kernel();
        let data = release(BUNDLED + 2, &img);
        let m = s.observe(&data, 10).unwrap();
        assert_eq!(s.db.state.status, 3);
        assert!(s.observe(&release(BUNDLED + 1, &img), 10).is_err());
        assert!(s
            .observe(&release(BUNDLED + 2, b"not the same release"), 10)
            .is_err());
        assert!(s.stage(&m, &img[..127]).is_err());
        assert!(!s.db.image(BUNDLED + 2).exists());
        s.stage(&m, &img).unwrap();
        assert!(s.observe(&release(BUNDLED + 3, &img), 10).is_err());
        let _lock = s.db.lock_disk().unwrap();
        s.db.begin().unwrap();
        s.db.restore().unwrap();
        assert_eq!(s.db.state.status, 5);
        assert!(s.observe(&release(BUNDLED + 1, &img), 10).is_err());
        s.observe(&data, 10).unwrap();
        assert_eq!(s.db.state.status, 5);
        assert!(s.prepare().is_err());
        s.observe(&release(BUNDLED + 3, &img), 10).unwrap();
        assert_eq!(s.db.state.status, 3);
    })
}

#[test]
fn invalid_metadata_cannot_advance_state() {
    sandbox(|s| {
        let img = kernel();
        let mut bad = release(BUNDLED + 1, &img);
        bad[40] ^= 16;
        assert!(s.observe(&bad, 8).is_err());
        let other =
            manifest::sign(&KEY, "mac-app-arm64", "0.10.13", BUNDLED + 1, 1, 123, &img).unwrap();
        assert!(s.observe(&other, 8).is_err());
        let raw = manifest::sign(&KEY, TARGET, "0.10.13", BUNDLED + 1, 20, 123, &img).unwrap();
        assert!(s.observe(&raw, 19).is_err());
        assert!(s.observe(&raw, 123).is_err());
        assert_eq!(s.db.state.highest, BUNDLED);
        assert_eq!(s.db.state.pending, 0);
        assert!(!s.db.catalog(BUNDLED + 1).exists());
        let m = s.observe(&raw, 20).unwrap();
        assert!(s.stage(&m, &img).is_err()); // expired since the check
        save(&s.db.image(BUNDLED + 1), &img).unwrap();
        assert!(s.image(BUNDLED + 1, true).is_err());
        assert!(s.image(BUNDLED + 1, false).is_ok()); // installed images stay bootable
    })
}

#[test]
fn boot_rechecks_both_files() {
    sandbox(|s| {
        let mut img = kernel();
        let data = release(BUNDLED + 1, &img);
        let m = s.observe(&data, 10).unwrap();
        s.stage(&m, &img).unwrap();
        assert!(s.image(BUNDLED + 1, true).is_ok());
        img[100] ^= 1;
        save(&s.db.image(BUNDLED + 1), &img).unwrap();
        assert!(s.image(BUNDLED + 1, true).is_err());
        assert!(s.image(BUNDLED + 1, false).is_err());
        save(&s.db.catalog(BUNDLED + 1), &release(BUNDLED + 2, &img)).unwrap();
        assert!(s.image(BUNDLED + 1, false).is_err());
    })
}

#[test]
fn offline_is_default_and_current_version_cannot_replace_itself() {
    sandbox(|s| {
        assert_eq!(s.automatic().unwrap(), None);
        s.on_quit(0).unwrap();
        let img = kernel();
        let data = manifest::sign(&KEY, TARGET, VERSION, BUNDLED, 1, u64::MAX, &img).unwrap();
        let m = s.observe(&data, 10).unwrap();
        assert_eq!(s.db.state.status, 2);
        assert!(s.stage(&m, &img).is_err());
        assert!(s.observe(&release(BUNDLED - 1, &img), 10).is_err());
        assert_eq!(s.db.state.pending, 0);
    })
}
