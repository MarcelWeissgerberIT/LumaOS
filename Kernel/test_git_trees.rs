//! Exercise the guest writer with host-backed memory, then let an
//! independent Git reader validate all of the generated trees.
mod memory {
    pub unsafe fn byte(p: u64) -> u64 {
        *(p as *const u8) as u64
    }
    pub unsafe fn put(p: u64, n: u64) {
        *(p as *mut u8) = n as u8;
    }
    pub unsafe fn read(p: u64) -> u64 {
        (p as *const u64).read_unaligned()
    }
    pub unsafe fn write(p: u64, n: u64) {
        (p as *mut u64).write_unaligned(n);
    }
}
mod paint {
    pub fn div(a: u64, b: u64) -> u64 {
        a / b
    }
}
mod vault {
    pub fn copy(dst: u64, src: u64, n: u64) {
        unsafe { std::ptr::copy(src as *const u8, dst as *mut u8, n as usize) }
    }
}
mod git_bundle;

use std::fs;
use std::process::Command;

#[test]
fn thirty_two_full_trees() {
    const STRIDE: usize = 4224;
    const SIZE: usize = 1152 * 1024;
    let mut records = vec![0u8; 32 * 8 * STRIDE];
    let mut pack = vec![0xa5u8; SIZE + 16];
    let mut scratch = vec![0xa5u8; 65536 + 16];
    let mut heads = vec![0xa5u8; 32 * 40 + 16];
    for (i, r) in records.chunks_exact_mut(STRIDE).enumerate() {
        r[0] = 8;
        r[16] = 15;
        r[24..32].copy_from_slice(&4096u64.to_le_bytes());
        r[32..40].copy_from_slice(&(1750000000 + i as u64).to_le_bytes());
        r[40] = 64;
        r[48..63].copy_from_slice(format!("long-file-{}.rsx", i % 8).as_bytes());
        r[64..128].fill(b'x');
        r[128..].fill(b' ');
        r[128..132].copy_from_slice(format!("{i:04}").as_bytes());
    }
    let src = records.as_ptr() as u64;
    let dst = pack.as_mut_ptr() as u64;
    let work = scratch.as_mut_ptr() as u64;
    let ids = heads.as_mut_ptr() as u64;
    assert_eq!(git_bundle::build(src, 33, dst, work, ids), 0);
    let len = git_bundle::build_project(src, 256, dst, work, ids, 0, true) as usize;
    assert!((1_048_576..SIZE).contains(&len));
    let dir = std::env::temp_dir().join(format!("luma-trees-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("full.bundle"), &pack[..len]).unwrap();
    let git = |args: &[&str]| {
        let result = Command::new("git")
            .current_dir(&dir)
            .env_clear()
            .env("HOME", &dir)
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ALLOW_PROTOCOL", "file")
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        result.stdout
    };
    git(&["clone", "-q", "--bare", "./full.bundle", "read.git"]);
    git(&["-C", "read.git", "fsck", "--strict", "--full"]);
    let log = git(&["-C", "read.git", "rev-list", "--reverse", "main"]);
    let expected: Vec<_> = heads[..1280]
        .chunks_exact(40)
        .flat_map(|id| id.iter().copied().chain([10]))
        .collect();
    assert_eq!(log, expected);
    assert_eq!(
        &git(&["-C", "read.git", "show", "main:long-file-7.rsx"])[..4],
        b"0255"
    );
    fs::remove_dir_all(dir).unwrap();
    for width in [0, 1, 7, 9] {
        records[0] = width;
        assert_eq!(
            git_bundle::build_project(src, 256, dst, work, ids, 0, true),
            0
        );
    }
    records[0] = 8;
    records[STRIDE + 48] = b'A';
    assert_eq!(
        git_bundle::build_project(src, 256, dst, work, ids, 0, true),
        0
    );
    assert_eq!(&pack[SIZE..], &[0xa5u8; 16]);
    assert_eq!(&scratch[65536..], &[0xa5u8; 16]);
    assert_eq!(&heads[1280..], &[0xa5u8; 16]);
}
