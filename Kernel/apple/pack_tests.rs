//! Small synthetic ELF64 inputs. Tests need no cross compiler or device.
use super::*;

const RELA: usize = 3 * PAGE;
const SH: usize = RELA + 24;

fn put(dst: &mut [u8], at: usize, n: u64) {
    dst[at..at + 8].copy_from_slice(&n.to_le_bytes());
}

fn elf(data: usize) -> Vec<u8> {
    let mut b = vec![0; SH + 3 * 64];
    b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    put(&mut b, 16, 2 | 183 << 16 | 1 << 32);
    put(&mut b, 24, ENTRY as u64);
    put(&mut b, 32, 64);
    put(&mut b, 40, SH as u64);
    put(&mut b, 52, 64 | 56 << 16 | 3 << 32 | 64 << 48);
    put(&mut b, 60, 3);
    for (i, flags) in [5, 4, 6].into_iter().enumerate() {
        let start = (i + 1) * PAGE;
        let size = if i == 2 { data } else { PAGE };
        let used = if i == 2 { 0 } else { PAGE };
        let values = [
            1 | flags << 32,
            start as u64,
            start as u64,
            start as u64,
            used as u64,
            size as u64,
            PAGE as u64,
        ];
        for (j, v) in values.into_iter().enumerate() {
            put(&mut b, 64 + 56 * i + 8 * j, v);
        }
    }
    put(&mut b, ENTRY, 0xd500_41bf_d503_4fdf);
    put(&mut b, RELA, ENTRY as u64);
    put(&mut b, RELA + 8, 283);
    put(&mut b, SH + 64 + 4, 1);
    put(&mut b, SH + 64 + 16, PAGE as u64);
    put(&mut b, SH + 64 + 32, PAGE as u64);
    let rel = SH + 128;
    put(&mut b, rel + 4, 4);
    put(&mut b, rel + 24, RELA as u64);
    put(&mut b, rel + 32, 24);
    put(&mut b, rel + 40, 1 << 32);
    put(&mut b, rel + 56, 24);
    b
}

#[test]
fn profiles_and_zero_fill() {
    for (len, expected) in [
        (45 * PAGE, "diagnostic"),
        (49 * PAGE + DISK, "RAM system (init + home)"),
    ] {
        let (image, references) = pack(&elf(len)).unwrap();
        assert_eq!(references, 1);
        assert_eq!(image.len(), 3 * PAGE + len);
        assert_eq!(inspect(&image).unwrap(), expected);
        assert_eq!(u64_at(&image, 304), 0xffff_fe00_0700_8040);
        assert_eq!(&image[320 + 8..320 + 12], b"_HDR");
        assert_eq!(&image[536 + 8..536 + 12], b"DATA");
        assert!(image[3 * PAGE..].iter().all(|&b| b == 0));
    }
}

#[test]
fn malformed_elf() {
    let input = elf(45 * PAGE);
    for end in [0, 7, 63, 64, 231, SH - 1, input.len() - 1] {
        assert!(pack(&input[..end]).is_err());
    }
    for (offset, value) in [
        (24, 0x4000),
        (32, u64::MAX),
        (40, u64::MAX),
        (64, 1 | 7 << 32),
        (64 + 8, u64::MAX),
        (64 + 16, 0),
        (64 + 40, u64::MAX),
        (64 + 48, 4096),
        (64 + 56 + 24, 0),
        (RELA, 0),
        (RELA + 8, 257),
        (SH + 128 + 4, 6),
        (SH + 128 + 24, u64::MAX),
        (SH + 128 + 32, 23),
        (SH + 128 + 32, 0),
        (SH + 128 + 40, u64::MAX),
        (SH + 128 + 56, 0),
    ] {
        let mut b = input.clone();
        put(&mut b, offset, value);
        assert!(pack(&b).is_err(), "ELF field {offset}");
    }
}

#[test]
fn malformed_macho() {
    let (mut image, _) = pack(&elf(45 * PAGE)).unwrap();
    for end in [0, 31, 32, 607, PAGE - 1, PAGE, ENTRY, image.len() - 1] {
        assert!(inspect(&image[..end]).is_err());
    }
    // Every command field except sizes and offsets is fixed. Sizes and
    // offsets must agree with the next segment or the actual file length.
    for i in (0..PAGE).chain(ENTRY..ENTRY + 8).chain([image.len() - 1]) {
        image[i] ^= 1;
        assert!(inspect(&image).is_err(), "Mach-O field {i}");
        image[i] ^= 1;
    }
    image.push(0);
    assert!(inspect(&image).is_err());
}

#[test]
fn embedded_programs() {
    let output = embed("home.bin", b"12345678").unwrap();
    assert!(output.contains("CRC: u64 = 2598427311;"));
    assert!(output.contains("include_bytes!(\"home.bin\")"));
    assert!(embed("init.bin", &[0; PAGE]).is_ok());
    for bytes in [0, 1, PAGE - 1, PAGE + 4] {
        assert!(embed("init.bin", &vec![0; bytes]).is_err());
    }
    assert!(embed("../home.bin", &[0; 8]).is_err());
}
