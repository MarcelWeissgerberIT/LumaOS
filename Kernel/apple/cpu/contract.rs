//! Pure checks shared by the J713 boot CPU and the host-side test binary.
//! MIDR parts: https://github.com/AsahiLinux/m1n1/blob/main/src/midr.h
//! Affinities: arch/arm64/boot/dts/apple/t8132.dtsi in the Linux tree.

pub const SIMULATION: u64 = 1;
pub const DONAN_E: u64 = 2;
pub const DONAN_P: u64 = 3;
pub const AFFINITY: u64 = 0xff00_ffff_ff;
pub const PROTECTION: u64 = (1 << 19) | (1 << 4) | (1 << 3); // WXN, SA0, SA

// Ignore only the variant and revision on Apple. The full affinity includes
// Aff3 and distinguishes a Donan performance core from an efficiency core.
// MIDR is a compatibility check, not an attestation of physical hardware.
pub fn identify(midr: u64, mpidr: u64) -> u64 {
    let core = mpidr & AFFINITY;
    if midr == 0x000f_0510 && core == 0 {
        return SIMULATION; // QEMU TCG "max", single boot CPU
    }
    if midr >> 32 != 0 || mpidr >> 40 != 0 {
        return 0;
    }
    let part = midr & 0xff0f_fff0;
    if part == 0x610f_0520 && core < 6 {
        DONAN_E
    } else if part == 0x610f_0530 && core >= 0x10100 && core <= 0x10103 {
        DONAN_P
    } else {
        0
    }
}

// Check for 16 KiB translations, at least 42 bits of physical addressing,
// AArch64 services, a usable timer and masked exceptions in little-endian EL1.
pub fn supported(mmfr0: u64, pfr0: u64, hz: u64, el: u64, daif: u64, sctlr: u64) -> bool {
    let granule = (mmfr0 >> 20) & 15;
    let range = mmfr0 & 15;
    let user = pfr0 & 15;
    (granule == 1 || granule == 2)
        && range >= 3
        && range <= 7
        && (user == 1 || user == 2)
        && hz >= 1000
        && hz <= 0xffff_ffff
        && el == 4
        && daif & 0x3c0 == 0x3c0
        && sctlr & 0x0300_0001 == 0 // EE, E0E and M
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn j713_cores_and_revisions() {
        for variant in 0..16u64 {
            for revision in 0..16u64 {
                let base = 0x610f_0000 | variant << 20 | revision;
                for affinity in 0..6 {
                    assert_eq!(identify(base | 0x520, 0x8000_0000 | affinity), DONAN_E);
                }
                for affinity in 0x10100..0x10104 {
                    assert_eq!(identify(base | 0x530, 0x8000_0000 | affinity), DONAN_P);
                }
            }
        }
    }

    #[test]
    fn reject_other_models_or_wrong_clusters() {
        let e = 0x611f_0520;
        let p = 0x611f_0530;
        for (midr, mpidr) in [
            (0x611f_0420, 0),
            (0x611f_0540, 0),
            (0x611f_0550, 0x10100),
            (0x611f_0580, 0),
            (0x611f_0650, 0x10100),
            (0x411f_0520, 0),
            (0x611e_0520, 0),
            (e | (1 << 32), 0),
            (e, 6),
            (e, 0x10100),
            (e, 1 << 32),
            (e, 1 << 40),
            (p, 0),
            (p, 0x10104),
            (p, 0x100),
        ] {
            assert_eq!(identify(midr, mpidr), 0, "MIDR {midr:x}, MPIDR {mpidr:x}");
        }
    }

    #[test]
    fn tcg_uses_separate_identity() {
        assert_eq!(identify(0x000f_0510, 0x8000_0000), SIMULATION);
        assert_eq!(identify(0x000f_0510, 1), 0);
        assert_eq!(identify(0x000f_0511, 0), 0);
        assert_eq!(identify(0, 0), 0);
    }

    #[test]
    fn translation_formats() {
        for granule in 0..16u64 {
            for range in 0..16u64 {
                let caps = range | (granule << 20);
                assert_eq!(
                    supported(caps, 1, 24_000_000, 4, 0x3c0, 0x30d0_0800),
                    matches!(granule, 1 | 2) && (3..=7).contains(&range)
                );
            }
        }
    }

    #[test]
    fn reject_unsuitable_entry_state() {
        let ready = |user, hz, el, flags, ctl| supported(0x10_0003, user, hz, el, flags, ctl);
        assert_eq!(PROTECTION, 0x80018);
        assert!(ready(2, 1_000_000_000, 4, 0x3c0, PROTECTION));
        for user in [0, 3, 15] {
            assert!(!ready(user, 24_000_000, 4, 0x3c0, 0));
        }
        for hz in [0, 999, 1 << 32] {
            assert!(!ready(1, hz, 4, 0x3c0, 0));
        }
        for el in [0, 8, 12] {
            assert!(!ready(1, 24_000_000, el, 0x3c0, 0));
        }
        for flag in 6..10 {
            assert!(!ready(1, 24_000_000, 4, 0x3c0 & !(1 << flag), 0));
        }
        for bit in [0, 24, 25] {
            assert!(!ready(1, 24_000_000, 4, 0x3c0, 1 << bit));
        }
    }
}
