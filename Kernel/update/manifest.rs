//! LumaOS preview update format, version 1. One detached catalog per payload.
//! The Ed25519 signature covers the exact first 128 bytes, including the format
//! and channel. Integers are unsigned little-endian. No paths or URLs are read
//! from the catalog. Callers select a fixed target, pin the public key, check
//! the sequence against trusted local state and verify the actual file bytes.

use super::ed25519;

const DOMAIN: &[u8; 16] = b"LUMAUPD\x01preview\0";
const SIGNED: usize = 128;
pub const MANIFEST_SIZE: usize = SIGNED + 64;
pub const MAX_PAYLOAD: u64 = 256 << 20;

#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    pub target: String,
    pub version: String,
    pub sequence: u64,
    pub created: u64,
    pub expires: u64,
    pub length: u64,
    pub sha512: [u8; 64],
}

impl Manifest {
    pub fn matches(&self, payload: &[u8]) -> bool {
        self.length == payload.len() as u64
            && (1..=MAX_PAYLOAD).contains(&self.length)
            && self.sha512 == ed25519::sha512(payload)
    }
}

fn target_id(target: &str) -> Result<u32, String> {
    match target {
        "desktop-arm64" => Ok(1), // kernel.elf
        "mac-app-arm64" => Ok(2), // Mac desktop ZIP
        _ => Err("Unknown update target".into()),
    }
}

fn triplet(version: &str) -> Result<[u32; 3], String> {
    let bad = "Expected a canonical major.minor.patch version";
    if version.len() > 32 {
        return Err(bad.into());
    }
    let mut parts = version.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let field = parts.next().ok_or(bad)?;
        *number = field.parse::<u32>().map_err(|_| bad)?;
        if number.to_string() != field {
            return Err(bad.into());
        }
    }
    if parts.next().is_some() {
        return Err(bad.into());
    }
    Ok(numbers)
}

fn bounds(sequence: u64, created: u64, expires: u64, length: u64) -> Result<(), String> {
    if sequence == 0 {
        return Err("Update sequence must be positive".into());
    }
    if created == 0 || expires <= created {
        return Err("Invalid update validity interval".into());
    }
    if !(1..=MAX_PAYLOAD).contains(&length) {
        return Err("Payload must be 1 byte to 256 MiB".into());
    }
    Ok(())
}

pub fn sign(
    seed: &[u8; 32],
    target: &str,
    version: &str,
    sequence: u64,
    created: u64,
    expires: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let length = payload.len() as u64;
    bounds(sequence, created, expires, length)?;
    let target = target_id(target)?;
    let numbers = triplet(version)?;
    let mut data = Vec::with_capacity(MANIFEST_SIZE);
    data.extend_from_slice(DOMAIN);
    data.extend_from_slice(&target.to_le_bytes());
    for part in numbers {
        data.extend_from_slice(&part.to_le_bytes());
    }
    for value in [sequence, created, expires, length] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(&ed25519::sha512(payload));
    let signature = ed25519::sign(seed, &data);
    data.extend_from_slice(&signature);
    Ok(data)
}

/// Pass Some(current Unix seconds) for *every* new download. None is reserved
/// for validating an already installed artifact against its saved catalog.
pub fn verify(
    data: &[u8],
    public: &[u8; 32],
    target: &str,
    now: Option<u64>,
) -> Result<Manifest, String> {
    let id = target_id(target)?;
    let data: &[u8; MANIFEST_SIZE] = data.try_into().map_err(|_| "Invalid update catalog size")?;
    let (body, signature) = data.split_at(SIGNED);
    if !ed25519::verify(public, body, signature.try_into().unwrap()) {
        return Err("Update signature rejected".into());
    }
    // All slices below lie inside the fixed, authenticated 128-byte body.
    let word = |pos: usize| u32::from_le_bytes(body[pos..pos + 4].try_into().unwrap());
    let wide = |pos: usize| u64::from_le_bytes(body[pos..pos + 8].try_into().unwrap());
    if !body.starts_with(DOMAIN) {
        return Err("Unsupported update format or channel".into());
    }
    if word(16) != id {
        return Err("Update target mismatch".into());
    }
    let (sequence, created, expires, length) = (wide(32), wide(40), wide(48), wide(56));
    bounds(sequence, created, expires, length)?;
    if let Some(time) = now {
        if time < created {
            return Err("Update is not yet valid".into());
        }
        if time >= expires {
            return Err("Update has expired".into());
        }
    }
    Ok(Manifest {
        target: target.into(),
        version: format!("{}.{}.{}", word(20), word(24), word(28)),
        sequence,
        created,
        expires,
        length,
        sha512: body[64..SIGNED].try_into().unwrap(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const TARGET: &str = "desktop-arm64";
    const APP: &str = "mac-app-arm64";
    const PAYLOAD: &[u8] = b"synthetic release bytes";
    // Disposable test input, never a release key.
    const TEST: [u8; 32] = [0x71; 32];

    fn signed() -> Vec<u8> {
        sign(&TEST, TARGET, "0.9.9", 42, 100, 200, PAYLOAD).unwrap()
    }

    #[test]
    fn exact_layout_and_round_trip() {
        let public = ed25519::public_key(&TEST);
        let data = signed();
        assert_eq!(data.len(), 192);
        assert_eq!(&data[0..16], b"LUMAUPD\x01preview\0");
        assert_eq!(&data[16..20], &1u32.to_le_bytes());
        assert_eq!(&data[32..40], &42u64.to_le_bytes());
        assert_eq!(&data[64..128], &ed25519::sha512(PAYLOAD));
        let m = verify(&data, &public, TARGET, Some(100)).unwrap();
        assert_eq!(m.version, "0.9.9");
        assert_eq!(m.sequence, 42);
        assert_eq!(m.target, TARGET);
        assert_eq!(m.length, PAYLOAD.len() as u64);
        assert!(m.matches(PAYLOAD));
        assert!(!m.matches(b"synthetic release byteS"));
        assert!(!m.matches(&PAYLOAD[1..]));
        assert_eq!(signed(), data);
        let app = sign(&TEST, APP, "12.345.4294967295", u64::MAX, 1, 200, PAYLOAD).unwrap();
        let m = verify(&app, &public, APP, Some(199)).unwrap();
        assert_eq!(m.version, "12.345.4294967295");
        assert_eq!(m.sequence, u64::MAX);
    }

    #[test]
    fn target_key_clock_and_exact_boundaries() {
        let p = ed25519::public_key(&TEST);
        let data = signed();
        for time in [0, 99, 200, 201, u64::MAX] {
            assert!(verify(&data, &p, TARGET, Some(time)).is_err());
        }
        assert!(verify(&data, &p, TARGET, Some(199)).is_ok());
        assert!(verify(&data, &p, TARGET, None).is_ok());
        let other = ed25519::public_key(&[0x72; 32]);
        assert!(verify(&data, &other, TARGET, None).is_err());
        assert!(verify(&data, &p, APP, None).is_err());
        assert!(verify(&data, &p, "generic", None).is_err());
        for len in 0..MANIFEST_SIZE {
            assert!(verify(&data[..len], &p, TARGET, None).is_err());
        }
        let mut extra = data;
        extra.push(0);
        assert!(verify(&extra, &p, TARGET, None).is_err());
    }

    #[test]
    fn metadata_payload_digest_and_signature_are_bound() {
        let p = ed25519::public_key(&TEST);
        let data = signed();
        for i in [
            0, 7, 8, 15, 16, 20, 24, 28, 32, 40, 48, 56, 64, 127, 128, 160, 191,
        ] {
            let mut changed = data.clone();
            changed[i] ^= 1;
            assert!(verify(&changed, &p, TARGET, None).is_err(), "offset {i}");
        }
    }

    #[test]
    fn invalid_but_signed_catalogs() {
        let p = ed25519::public_key(&TEST);
        for (pos, value) in [
            (0, 0),
            (8, 0),
            (16, 3),
            (32, 0),
            (40, 0),
            (48, 100),
            (48, 99),
            (56, 0),
            (56, MAX_PAYLOAD + 1),
            (56, u64::MAX),
        ] {
            let mut data = signed();
            data[pos..pos + 8].copy_from_slice(&value.to_le_bytes());
            let signature = ed25519::sign(&TEST, &data[..SIGNED]);
            data[SIGNED..].copy_from_slice(&signature);
            assert!(verify(&data, &p, TARGET, None).is_err(), "field {pos}");
        }
    }

    #[test]
    fn publication_constraints() {
        for version in [
            "",
            "1.0",
            "1.2.3.4",
            "1.2.03",
            "+1.2.3",
            "1.2.3\n",
            "1.2.3-preview",
            "1..3",
            "4294967296.0.0",
            "1.-1.0",
        ] {
            assert!(sign(&TEST, TARGET, version, 1, 1, 2, PAYLOAD).is_err());
        }
        assert!(sign(&TEST, "../../", "0.9.9", 1, 1, 2, PAYLOAD).is_err());
        assert!(sign(&TEST, TARGET, "0.9.9", 1, 1, 2, b"").is_err());
        assert!(sign(&TEST, TARGET, "0.9.9", 0, 1, 2, PAYLOAD).is_err());
        assert!(sign(&TEST, TARGET, "0.9.9", 1, 2, 2, PAYLOAD).is_err());
        assert!(bounds(1, 1, 2, MAX_PAYLOAD).is_ok());
    }
}
