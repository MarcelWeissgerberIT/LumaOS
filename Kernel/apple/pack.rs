//! Host tool for the fixed ARM64 layout in image.ld and entry.S.
//! --inspect checks the file layout only. Firmware authorization and the
//! hardware handoff are separate steps. No OS image is executed here.
#![forbid(unsafe_code)]

use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

const PAGE: usize = 0x4000;
const DISK: usize = 32 << 20;
const LIMIT: usize = DISK + (1 << 20); // image.ld bounds __stack_top
const VIRTUAL: u64 = 0xffff_fe00_0700_4000;
const ENTRY: usize = PAGE + 64;
const ARM64: u32 = 0x0100_000c;
const MH_FILESET: u32 = 12;
const THREAD: usize = 288;
const SEGMENT: usize = 72;
const COMMANDS: usize = THREAD + 4 * SEGMENT;
const NAMES: [&[u8; 4]; 4] = [b"_HDR", b"TEXT", b"RODA", b"DATA"];
const ACCESS: [u32; 4] = [1, 5, 1, 3]; // R, RX, R, RW
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn read_file(path: &Path, max: usize) -> Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err("input exceeds the layout limit".into());
    }
    Ok(bytes)
}

// Check the extent before indexing any fixed-size record. ELF offsets and
// lengths come from the input, including those used for zero-filled memory.
fn region(bytes: &[u8], offset: usize, n: usize) -> Result<&[u8]> {
    bytes
        .get(offset..)
        .and_then(|b| b.get(..n))
        .ok_or_else(|| "truncated record".into())
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap())
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}
fn size(b: &[u8], at: usize) -> Result<usize> {
    Ok(usize::try_from(u64_at(b, at))?)
}

fn check_relocations(elf: &[u8], table: &[u8]) -> Result<usize> {
    let mut count = 0;
    for section in table.chunks_exact(64) {
        match u32_at(section, 4) {
            4 => (), // SHT_RELA
            6 | 9 | 11 | 19 => return Err("dynamic or unsupported relocation section".into()),
            _ => continue,
        }
        let length = size(section, 32)?;
        if u64_at(section, 56) != 24 || length % 24 != 0 {
            return Err("invalid ELF64 RELA record size".into());
        }
        let relas = region(elf, size(section, 24)?, length)?;
        let target = table
            .chunks_exact(64)
            .nth(u32_at(section, 44) as usize)
            .ok_or("missing relocation target section")?;
        let base = u64_at(target, 16);
        let len = u64_at(target, 32);
        for rela in relas.chunks_exact(24) {
            // PC-relative references and page-relative low bits survive
            // the firmware's slide by a multiple of 16 KiB.
            let width = match u32_at(rela, 8) {
                260 => 8, // PREL64
                262 => 2, // PREL16
                261 | 273..=280 | 282..=286 | 299 => 4,
                other => return Err(format!("unsupported ARM64 relocation {other}").into()),
            };
            let at = u64_at(rela, 0);
            if at < base || len < width || at - base > len - width {
                return Err("relocation outside its target section".into());
            }
            count += 1;
        }
    }
    if count == 0 {
        return Err("missing relocation records".into());
    }
    Ok(count)
}

fn words(output: &mut Vec<u8>, values: &[u32]) {
    for value in values {
        output.extend(value.to_le_bytes());
    }
}

fn segment(header: &mut Vec<u8>, index: usize, start: usize, n: usize) {
    words(header, &[0x19, SEGMENT as u32]); // LC_SEGMENT_64
    header.extend(NAMES[index]);
    header.extend([0; 12]);
    for value in [VIRTUAL + start as u64, n as u64, start as u64, n as u64] {
        header.extend(value.to_le_bytes());
    }
    words(header, &[ACCESS[index], ACCESS[index], 0, 0]);
}

fn pack(elf: &[u8]) -> Result<(Vec<u8>, usize)> {
    let header = region(elf, 0, 64)?;
    if &header[..7] != b"\x7fELF\x02\x01\x01"
        || u16_at(header, 16) != 2
        || u16_at(header, 18) != 183
        || u32_at(header, 20) != 1
        || size(header, 24)? != ENTRY
        || u16_at(header, 52) != 64
        || u16_at(header, 54) != 56
        || u16_at(header, 56) != 3
        || u16_at(header, 58) != 64
    {
        return Err("expected static ARM64 ELF64 with three LOAD segments and entry 0x4040".into());
    }
    let ph = region(elf, size(header, 32)?, 3 * 56)?;
    let sections = region(elf, size(header, 40)?, 64 * u16_at(header, 60) as usize)?;
    let references = check_relocations(elf, sections)?;
    let mut commands = Vec::new();
    words(
        &mut commands,
        &[0xfeed_facf, ARM64, 2, MH_FILESET, 5, COMMANDS as u32, 4, 0],
    );
    words(&mut commands, &[5, THREAD as u32, 6, 68]); // LC_UNIXTHREAD, ARM_THREAD_STATE64
    commands.extend([0; 32 * 8]);
    commands.extend((VIRTUAL + ENTRY as u64).to_le_bytes());
    words(&mut commands, &[0, 0]);
    segment(&mut commands, 0, 0, PAGE);
    let mut image = vec![0; PAGE];
    for (i, p) in ph.chunks_exact(56).enumerate() {
        let start = image.len();
        let offset = size(p, 8)?;
        let used = size(p, 32)?;
        let total = size(p, 40)?;
        if u32_at(p, 0) != 1
            || u32_at(p, 4) != [5, 4, 6][i]
            || size(p, 16)? != start
            || size(p, 24)? != start
            || size(p, 48)? != PAGE
            || offset < PAGE
            || offset % PAGE != 0
            || total == 0
            || total % PAGE != 0
            || total > LIMIT - start
            || used > total
            || (i < 2 && used == 0)
        {
            return Err(format!("invalid ARM64 LOAD segment {i}").into());
        }
        segment(&mut commands, i + 1, start, total);
        image.extend(region(elf, offset, used)?);
        image.resize(start + total, 0);
    }
    image[..commands.len()].copy_from_slice(&commands);
    inspect(&image)?;
    Ok((image, references))
}

// Parse the final bytes independently of ELF and the writer. Accept only the
// exact profile LumaOS emits, including all unused fields and header padding.
fn inspect(image: &[u8]) -> Result<&'static str> {
    let hdr = region(image, 0, PAGE)?;
    if image.len() > LIMIT
        || u32_at(hdr, 0) != 0xfeed_facf
        || u32_at(hdr, 4) != ARM64
        || u32_at(hdr, 8) != 2
        || u32_at(hdr, 12) != MH_FILESET
        || u32_at(hdr, 16) != 5
        || u32_at(hdr, 20) != COMMANDS as u32
        || u32_at(hdr, 24) != 4
        || u32_at(hdr, 28) != 0
        || hdr[32 + COMMANDS..].iter().any(|&v| v != 0)
    {
        return Err("invalid LumaOS Mach-O header".into());
    }
    let state = &hdr[32..32 + THREAD];
    if u32_at(state, 0) != 5
        || u32_at(state, 4) != THREAD as u32
        || u32_at(state, 8) != 6
        || u32_at(state, 12) != 68
        || state[16..272].iter().any(|&v| v != 0)
        || u64_at(state, 272) != VIRTUAL + ENTRY as u64
        || u64_at(state, 280) != 0
    {
        return Err("invalid ARM64 thread state or PC".into());
    }
    let mut pos = 0;
    let mut data = 0;
    let segments = &hdr[32 + THREAD..32 + COMMANDS];
    for (i, s) in segments.chunks_exact(SEGMENT).enumerate() {
        let n = size(s, 32)?;
        if u32_at(s, 0) != 0x19
            || u32_at(s, 4) != SEGMENT as u32
            || &s[8..12] != NAMES[i]
            || s[12..24].iter().any(|&v| v != 0)
            || u64_at(s, 24) != VIRTUAL + pos as u64
            || size(s, 40)? != pos
            || size(s, 48)? != n
            || n == 0
            || n % PAGE != 0
            || n > image.len() - pos
            || (i == 0 && n != PAGE)
            || u32_at(s, 56) != ACCESS[i]
            || u32_at(s, 60) != ACCESS[i]
            || u64_at(s, 64) != 0
        {
            return Err(format!("invalid Mach-O segment {i}").into());
        }
        if i == 3 {
            data = n;
        }
        pos += n;
    }
    if pos != image.len() {
        return Err("unmapped bytes after DATA".into());
    }
    if image[pos - data..].iter().any(|&v| v != 0) {
        return Err("expected an empty DATA reservation".into());
    }
    // entry.S masks interrupts and selects SP_EL1 before accessing memory.
    if u32_at(image, ENTRY) != 0xd503_4fdf || u32_at(image, ENTRY + 4) != 0xd500_41bf {
        return Err("unexpected entry instructions".into());
    }
    match data {
        n if n == 45 * PAGE => Ok("diagnostic"),
        n if n == 47 * PAGE + DISK => Ok("RAM system (init)"),
        n if n == 49 * PAGE + DISK => Ok("RAM system (init + home)"),
        _ => Err("unexpected DATA reservation".into()),
    }
}

fn embed(name: &str, data: &[u8]) -> Result<String> {
    if !matches!(name, "init.bin" | "home.bin")
        || data.is_empty()
        || data.len() > PAGE
        || data.len() % 4 != 0
    {
        return Err("expected init.bin or home.bin, 1 to 4096 ARM64 instructions".into());
    }
    // CRC-32 catches accidental damage before the guest copies the program.
    let mut crc = !0u32;
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    Ok(format!(
        "pub const SIZE: u64 = {};\npub const CRC: u64 = {};\n\
                pub const INIT: &[u8; {}] = include_bytes!(\"{name}\");\n",
        data.len(),
        !crc,
        data.len()
    ))
}

const USAGE: &str = "LumaPack --inspect IMAGE.macho\nLumaPack INPUT.elf OUTPUT.macho\nLumaPack --embed PROGRAM.bin OUTPUT.inc";

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "--help" || cmd == "-h" => println!("{USAGE}"),
        [cmd, image] if cmd == "--inspect" => {
            let bytes = read_file(image.as_ref(), LIMIT)?;
            let mode = inspect(&bytes)?;
            println!(
                "LAYOUT PASS | ARM64 | {mode} | {} bytes | PC={:#x} | R/RX/R/RW",
                bytes.len(),
                VIRTUAL + ENTRY as u64
            );
            println!(
                "File structure only. Firmware authorization and physical boot remain unverified."
            );
        }
        [cmd, input, out] if cmd == "--embed" => {
            let src = Path::new(input);
            let name = src
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("invalid program name")?;
            let data = read_file(src, PAGE)?;
            fs::write(out, embed(name, &data)?)?;
        }
        [input, out] if !input.to_string_lossy().starts_with('-') => {
            let (image, references) = pack(&read_file(input.as_ref(), 2 * LIMIT)?)?;
            fs::write(out, &image)?;
            println!("MACHO PASS | ARM64 | {} bytes | offset={ENTRY:#x} | R/RX/R/RW | {references} slide-safe references", image.len());
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    if let Err(e) = run() {
        eprintln!("LumaPack  {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
#[path = "pack_tests.rs"]
mod tests;
