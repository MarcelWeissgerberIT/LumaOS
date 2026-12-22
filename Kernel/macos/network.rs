//! Network policy for the built-in desktop and every supervised update trial.
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

#[cfg(signed_desktop)]
#[path = "../update/sha512.rs"]
mod sha512;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Check,
    Offline,
    Zunder,
    Network,
}

impl Mode {
    pub fn parse(arg: Option<&OsStr>, unattended: bool) -> Option<Self> {
        if let Some(option) = arg {
            match option.to_str()? {
                name if name.starts_with("-psn_") => (),
                "--check" => return Some(Self::Check),
                "--offline" => return Some(Self::Offline),
                "--zunder" => return Some(Self::Zunder),
                "--network" => return Some(Self::Network),
                _ => return None,
            }
        }
        // Finder supplies the adapter. The guest keeps it disabled until the
        // user chooses to enable networking in Zunder on this boot.
        Some(if unattended {
            Self::Offline
        } else {
            Self::Zunder
        })
    }

    pub fn configure(self, kernel: &Path, desktop: &mut Command) -> Result<(), String> {
        desktop.env_remove("LUMA_CA_SHA512");
        if self == Self::Offline {
            return Ok(());
        }
        let file = kernel.join("net/roots.bin");
        if file.is_symlink() || !file.is_file() {
            return Err("Missing TLS trust anchors".into());
        }
        #[cfg(signed_desktop)]
        {
            use std::fmt::Write;
            use std::io::Read;
            const ROOTS: &[u8] = include_bytes!("../net/roots.bin");
            let mut actual = Vec::new();
            std::fs::File::open(file)
                .and_then(|f| f.take(ROOTS.len() as u64 + 1).read_to_end(&mut actual))
                .map_err(|e| e.to_string())?;
            if actual != ROOTS {
                return Err("TLS trust anchors differ from the signed desktop".into());
            }
            // The bridge rechecks the exact bytes it passes to each VM.
            let mut digest = String::with_capacity(128);
            for byte in sha512::digest(&[ROOTS]) {
                write!(digest, "{byte:02x}").unwrap();
            }
            desktop.env("LUMA_CA_SHA512", digest);
        }
        match self {
            Self::Zunder => desktop.arg("--zunder"),
            Self::Network => desktop.arg("--network"),
            _ => return Ok(()),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finder_waits_for_consent_and_unattended_boot_has_no_adapter() {
        for arg in [None, Some(OsStr::new("-psn_0_12345"))] {
            assert_eq!(Mode::parse(arg, false), Some(Mode::Zunder));
            assert_eq!(Mode::parse(arg, true), Some(Mode::Offline));
        }
        for unattended in [true, false] {
            for (name, mode) in [
                ("--check", Mode::Check),
                ("--offline", Mode::Offline),
                ("--zunder", Mode::Zunder),
                ("--network", Mode::Network),
            ] {
                assert_eq!(Mode::parse(Some(OsStr::new(name)), unattended), Some(mode));
            }
            assert_eq!(Mode::parse(Some(OsStr::new("--net")), unattended), None);
        }
    }

    #[cfg(signed_desktop)]
    #[test]
    fn signed_launch_rejects_modified_anchors_but_offline_boot_needs_none() {
        let kernel = std::env::temp_dir().join(format!("luma-anchors-{}", std::process::id()));
        std::fs::create_dir(&kernel).unwrap();
        let mut desktop = Command::new("desktop");
        Mode::Offline.configure(&kernel, &mut desktop).unwrap();
        assert!(desktop.get_args().next().is_none());
        std::fs::create_dir(kernel.join("net")).unwrap();
        let path = kernel.join("net/roots.bin");
        let mut bytes = include_bytes!("../net/roots.bin").to_vec();
        std::fs::write(&path, &bytes).unwrap();
        Mode::Zunder.configure(&kernel, &mut desktop).unwrap();
        assert_eq!(desktop.get_args().next(), Some(OsStr::new("--zunder")));
        bytes[32] ^= 1;
        std::fs::write(&path, &bytes).unwrap();
        for mode in [Mode::Check, Mode::Zunder, Mode::Network] {
            assert!(mode.configure(&kernel, &mut desktop).is_err());
        }
        std::fs::remove_dir_all(kernel).unwrap();
    }
}
