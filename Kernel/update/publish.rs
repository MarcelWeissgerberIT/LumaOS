//! Offline publishing tool. Private keys are raw Ed25519 seeds kept outside
//! Git. Only public keys, detached manifests and payloads are distributed.
//! Build with rustc --edition=2021 -Dwarnings -O publish.rs -o LumaPublish.
pub mod ed25519;
pub mod manifest;

use std::env;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const HELP: &str = "\
LumaPublish · offline preview signing
  LumaPublish keygen PRIVATE PUBLIC
  LumaPublish public PRIVATE PUBLIC
  LumaPublish sign PRIVATE TARGET VERSION SEQUENCE CREATED EXPIRES PAYLOAD MANIFEST
  LumaPublish verify PUBLIC TARGET PAYLOAD MANIFEST

PRIVATE must be a path to a 0600 seed in a private 0700 directory outside Git.
PRIVATE and PUBLIC are separate 32-byte binary files. All outputs must be new.
TARGET is desktop-arm64 (kernel.elf) or mac-app-arm64 (desktop ZIP).
VERSION is major.minor.patch. SEQUENCE increases per target, starting at 1.
CREATED and EXPIRES are Unix seconds. Verify with a trusted public key.
The installer also checks the sequence against its local update history.";

struct Seed([u8; 32]);

impl Drop for Seed {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            // Clear this owned buffer even when returning through an error.
            // SAFETY: the live exclusive reference covers this byte.
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
    }
}

fn owner() -> u32 {
    // Provided by the Unix system runtime linked by Rust's standard library.
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: geteuid has no pointer arguments or mutable caller state.
    unsafe { geteuid() }
}

fn output_path(path: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().ok_or("Expected a file path")?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let dir = parent
        .canonicalize()
        .map_err(|_| "Cannot resolve output directory")?;
    Ok(dir.join(name))
}

fn private_path(path: &Path) -> Result<PathBuf, String> {
    let path = output_path(path)?;
    let parent = path.parent().ok_or("Missing private directory")?;
    let info = parent
        .metadata()
        .map_err(|_| "Cannot inspect private directory")?;
    if !info.is_dir() || info.uid() != owner() || info.mode() & 0o7777 != 0o700 {
        return Err("Use a private directory you own with mode 0700".into());
    }
    for dir in parent.ancestors() {
        match dir.join(".git").symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return Err("Keep private keys outside Git working trees".into()),
        }
        if dir.ends_with(".git") || (dir.join("HEAD").is_file() && dir.join("objects").is_dir()) {
            return Err("Keep private keys outside Git repositories".into());
        }
    }
    Ok(path)
}

fn open_input(path: &Path, max: u64) -> Result<(File, Metadata), String> {
    let info = path
        .symlink_metadata()
        .map_err(|_| "Cannot inspect input file")?;
    if !info.is_file() || !(1..=max).contains(&info.len()) {
        return Err("Expected a nonempty regular file within the size limit".into());
    }
    let file = File::open(path).map_err(|_| "Cannot open input file")?;
    let opened = file.metadata().map_err(|_| "Cannot inspect opened file")?;
    if !opened.is_file()
        || opened.dev() != info.dev()
        || opened.ino() != info.ino()
        || opened.len() != info.len()
    {
        return Err("Input file changed while opening".into());
    }
    Ok((file, opened))
}

fn read_exact(mut file: File, out: &mut [u8]) -> Result<(), String> {
    file.read_exact(out).map_err(|_| "Incomplete input file")?;
    if file
        .read(&mut [0u8])
        .map_err(|_| "Cannot check input file length")?
        != 0
    {
        return Err("Unexpected additional bytes".into());
    }
    Ok(())
}

fn private_metadata(info: &Metadata) -> Result<(), String> {
    if !info.is_file()
        || info.uid() != owner()
        || info.mode() & 0o7777 != 0o600
        || info.nlink() != 1
    {
        return Err("Private key must be a user-owned 0600 regular file with one link".into());
    }
    Ok(())
}

fn read_private(path: &Path) -> Result<Seed, String> {
    let (file, info) = open_input(&private_path(path)?, 32)?;
    private_metadata(&info)?;
    let mut seed = Seed([0; 32]);
    read_exact(file, &mut seed.0)?;
    Ok(seed)
}

fn fixed<const N: usize>(path: &Path) -> Result<[u8; N], String> {
    let (file, _) = open_input(path, N as u64)?;
    let mut buf = [0; N];
    read_exact(file, &mut buf)?;
    Ok(buf)
}

fn payload(path: &Path, length: Option<u64>) -> Result<Vec<u8>, String> {
    let (file, info) = open_input(path, manifest::MAX_PAYLOAD)?;
    if length.is_some_and(|wanted| wanted != info.len()) {
        return Err("Payload length mismatch".into());
    }
    let mut bytes = vec![0; info.len() as usize];
    read_exact(file, &mut bytes)?;
    Ok(bytes)
}

fn write_new(path: &Path, data: &[u8], private: bool) -> Result<(), String> {
    let mode = if private { 0o600 } else { 0o644 };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|_| "Cannot create output file. Use a new path in a writable directory")?;
    if private {
        private_metadata(&file.metadata().map_err(|_| "Cannot inspect new key file")?)?;
    }
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Cannot save output file")?;
    Ok(())
}

fn generate(private: &Path, public: &Path) -> Result<(), String> {
    let private = private_path(private)?;
    let public = output_path(public)?;
    if private == public
        || public
            .try_exists()
            .map_err(|_| "Cannot inspect public key path")?
    {
        return Err("Choose a separate new path for the public key".into());
    }
    let mut seed = Seed([0; 32]);
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut seed.0))
        .map_err(|_| "Cannot read operating system randomness")?;
    let key = ed25519::public_key(&seed.0);
    write_new(&private, &seed.0, true)?;
    write_new(&public, &key, false).map_err(|_| {
        "Private key saved. Export its public key separately with LumaPublish public".to_string()
    })
}

fn number(value: &str) -> Result<u64, String> {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Expected an unsigned decimal integer".into());
    }
    value.parse().map_err(|_| "Integer out of range".into())
}

fn now() -> Result<u64, String> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|t| t.as_secs())
        .map_err(|_| "Invalid system clock".into())
}

fn verify(
    public: &Path,
    target: &str,
    file: &Path,
    catalog: &Path,
) -> Result<manifest::Manifest, String> {
    let key = fixed::<32>(public)?;
    let data = fixed::<{ manifest::MANIFEST_SIZE }>(catalog)?;
    let m = manifest::verify(&data, &key, target, Some(now()?))?;
    if !m.matches(&payload(file, Some(m.length))?) {
        return Err("Payload digest mismatch".into());
    }
    Ok(m)
}

fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["--help"] | ["-h"] => println!("{HELP}"),
        ["keygen", private, public] => {
            generate(Path::new(private), Path::new(public))?;
            println!("Created a private seed and public verification key");
        }
        ["public", private, public] => {
            let seed = read_private(Path::new(private))?;
            write_new(Path::new(public), &ed25519::public_key(&seed.0), false)?;
            println!("Public verification key exported");
        }
        ["sign", private, target, version, sequence, created, expires, file, catalog] => {
            let bytes = payload(Path::new(file), None)?;
            let seed = read_private(Path::new(private))?;
            let data = manifest::sign(
                &seed.0,
                target,
                version,
                number(sequence)?,
                number(created)?,
                number(expires)?,
                &bytes,
            )?;
            let public = ed25519::public_key(&seed.0);
            drop(seed);
            let m = manifest::verify(&data, &public, target, Some(now()?))?;
            if !m.matches(&bytes) {
                return Err("Signed payload check failed".into());
            }
            write_new(Path::new(catalog), &data, false)?;
            println!("Signed {} {} sequence {}", m.target, m.version, m.sequence);
        }
        ["verify", public, target, file, catalog] => {
            let m = verify(
                Path::new(public),
                target,
                Path::new(file),
                Path::new(catalog),
            )?;
            println!(
                "Verified {} {} sequence {} · {} bytes · expires {}",
                m.target, m.version, m.sequence, m.length, m.expires
            );
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, DirBuilder, Permissions};
    use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let seq = NEXT.fetch_add(1, Ordering::Relaxed);
                let dir = env::temp_dir().join(format!("luma-publish-{}-{seq}", std::process::id()));
                match DirBuilder::new().mode(0o700).create(&dir) {
                    Ok(()) => return Self(dir),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("Cannot create publisher test directory {e}"),
                }
            }
        }

        fn path(&self, name: &str) -> String {
            self.0.join(name).into_os_string().into_string().unwrap()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn offline_release_and_verification() {
        let tmp = Scratch::new();
        let private = tmp.path("test.seed");
        let public = tmp.path("test.pub");
        let exported = tmp.path("exported.pub");
        let file = tmp.path("kernel.elf");
        let catalog = tmp.path("kernel.elf.luma");
        let target = "desktop-arm64";
        let keygen = ["keygen", &private, &public];
        run(&keygen).unwrap();
        let info = fs::metadata(&private).unwrap();
        assert_eq!(info.mode() & 0o7777, 0o600);
        assert_eq!(info.len(), 32);
        assert_eq!(fs::metadata(&public).unwrap().len(), 32);
        assert!(run(&keygen).is_err());
        assert!(run(&["keygen", &private, &exported]).is_err());
        run(&["public", &private, &exported]).unwrap();
        assert_eq!(fs::read(&public).unwrap(), fs::read(&exported).unwrap());
        fs::write(&file, b"example").unwrap();
        let time = now().unwrap();
        let created = time.to_string();
        let expires = (time + 3600).to_string();
        let sign = [
            "sign", &private, target, "1.0.0", "7", &created, &expires, &file, &catalog,
        ];
        run(&sign).unwrap();
        assert_eq!(
            fs::metadata(&catalog).unwrap().len(),
            manifest::MANIFEST_SIZE as u64
        );
        assert!(run(&sign).is_err());
        let check = ["verify", &public, target, &file, &catalog];
        run(&check).unwrap();
        assert!(run(&["verify", &public, "mac-app-arm64", &file, &catalog]).is_err());
        fs::write(&file, b"examplE").unwrap();
        assert!(run(&check).is_err());
        fs::write(&file, b"example!").unwrap();
        assert!(run(&check).is_err());
        fs::write(&file, b"example").unwrap();
        fs::write(&catalog, [0; manifest::MANIFEST_SIZE + 1]).unwrap();
        assert!(run(&check).is_err());
    }

    #[test]
    fn private_file_permissions_and_repository_boundaries() {
        let tmp = Scratch::new();
        let private = tmp.0.join("test.seed");
        let public = tmp.0.join("test.pub");
        assert!(generate(&private, &private).is_err());
        assert!(!private.exists());
        fs::write(tmp.0.join(".git"), b"worktree marker").unwrap();
        assert!(generate(&private, &public).is_err());
        assert!(!private.exists());
        fs::remove_file(tmp.0.join(".git")).unwrap();
        fs::set_permissions(&tmp.0, Permissions::from_mode(0o755)).unwrap();
        assert!(generate(&private, &public).is_err());
        fs::set_permissions(&tmp.0, Permissions::from_mode(0o700)).unwrap();
        generate(&private, &public).unwrap();
        fs::set_permissions(&private, Permissions::from_mode(0o644)).unwrap();
        assert!(read_private(&private).is_err());
        fs::set_permissions(&private, Permissions::from_mode(0o600)).unwrap();
        let alias = tmp.0.join("link");
        symlink(&private, &alias).unwrap();
        assert!(read_private(&alias).is_err());
        assert!(write_new(&alias, &[42; 32], false).is_err());
        fs::remove_file(&alias).unwrap();
        fs::hard_link(&private, &alias).unwrap();
        assert!(read_private(&private).is_err());
        fs::remove_file(&alias).unwrap();
        assert!(read_private(&private).is_ok());
        fs::create_dir(tmp.0.join(".git")).unwrap();
        assert!(read_private(&private).is_err());
    }

    #[test]
    fn reject_invalid_inputs_before_publishing() {
        let tmp = Scratch::new();
        let private = tmp.path("test.seed");
        let public = tmp.path("test.pub");
        let file = tmp.path("mac.zip");
        let catalog = tmp.path("mac.zip.luma");
        run(&["keygen", &private, &public]).unwrap();
        fs::write(&file, b"example").unwrap();
        let mut sign = [
            "sign",
            &private,
            "mac-app-arm64",
            "0.9.9",
            "1",
            "1",
            "2",
            &file,
            &catalog,
        ];
        assert!(run(&sign).is_err()); // expired
        sign[6] = "18446744073709551615";
        for bad in ["0", "", "-1", "+1", " 2", "18446744073709551616"] {
            sign[4] = bad;
            assert!(run(&sign).is_err());
        }
        sign[4] = "1";
        fs::write(&file, []).unwrap();
        assert!(run(&sign).is_err());
        File::create(&file)
            .unwrap()
            .set_len(manifest::MAX_PAYLOAD + 1)
            .unwrap();
        assert!(run(&sign).is_err());
        assert!(!Path::new(&catalog).exists());
    }
}
