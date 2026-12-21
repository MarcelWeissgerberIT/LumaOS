//! Parse only the hardware fields used by the report. Raw ioreg output is
//! transient, and cannot be included in an error or in the public report.
use super::{probe, profile};

#[derive(Default, Debug)]
pub struct Hardware {
    pub version: Option<String>,
    pub arm64: Option<bool>,
    pub vm: Option<bool>,
    pub model: Option<String>,
    pub product: Option<String>,
    pub brand: Option<String>,
    pub cores: Option<u64>,
    pub ram: Option<u64>,
    pub page: Option<u64>,
    pub tree_model: Option<String>,
    pub target: Option<String>,
    pub platform: Option<String>,
    pub chip: Option<u64>,
    pub board: Option<u64>,
    pub dram_base: Option<u64>,
    pub dram_size: Option<u64>,
    pub nodes: Option<Vec<&'static str>>,
}

pub fn expected(field: &[u8]) -> &str {
    std::str::from_utf8(field.strip_suffix(&[0]).unwrap()).unwrap()
}

impl Hardware {
    // Match the static identity, not live boot_args, MMU or driver support.
    pub fn status(&self) -> &'static str {
        let model = self.model.as_deref();
        if self.vm == Some(true) || model.is_some_and(|s| s.starts_with("VirtualMac")) {
            return "virtual";
        }
        if self.arm64 == Some(false)
            || self
                .brand
                .as_deref()
                .is_some_and(|s| s.starts_with("Intel"))
        {
            return "unsupported";
        }
        if matches!((model, self.tree_model.as_deref()), (Some(a), Some(b)) if a != b) {
            return "conflict";
        }
        if self.arm64 != Some(true) || model.is_none() {
            return "incomplete";
        }
        let air = model == Some(expected(profile::AIR_MODEL));
        let (target_type, platform_name, chip_id, board_id, brand) = if air {
            (
                expected(profile::AIR_TARGET),
                expected(profile::AIR_PLATFORM),
                profile::AIR_CHIP,
                profile::AIR_BOARD,
                "Apple M4",
            )
        } else if model == Some(expected(profile::MODEL)) {
            (
                expected(profile::TARGET),
                expected(profile::PLATFORM),
                profile::CHIP,
                profile::BOARD,
                "Apple M5 Max",
            )
        } else {
            return "missing_profile";
        };
        if self.tree_model.is_none()
            || self.vm.is_none()
            || self.cores.is_none()
            || self.brand.is_none()
        {
            return "incomplete";
        }
        let (Some(target), Some(platform), Some(chip), Some(board)) =
            (&self.target, &self.platform, self.chip, self.board)
        else {
            return "incomplete";
        };
        // The ADT target is case-sensitive. The firmware's BoardConfig
        // (J713AP) and Linux's lowercased compatible string are distinct.
        if target != target_type
            || platform != platform_name
            || chip != chip_id
            || board != board_id
            || self.brand.as_deref() != Some(brand)
            || (air && self.product.as_deref().is_some_and(|s| !air_product(s)))
        {
            return "conflict";
        }
        let (Some(base), Some(size), Some(ram), Some(page)) =
            (self.dram_base, self.dram_size, self.ram, self.page)
        else {
            return "incomplete";
        };
        if page != profile::PAGE || size != ram || !profile::dram(base, size) {
            return "memory";
        }
        "match"
    }
}

// Firmware descriptions are optional. If supplied, reject a different
// product, display size or chip even when the numeric fields match.
fn air_product(name: &str) -> bool {
    name == "MacBook Air"
        || name
            .strip_prefix("MacBook Air (")
            .and_then(|s| s.strip_suffix(')'))
            .is_some_and(|details| {
                details
                    .split(", ")
                    .all(|field| matches!(field, "13-inch" | "M4" | "2025"))
            })
}

fn sysctl(key: &str) -> Option<String> {
    let output = probe("/usr/sbin/sysctl", &["-n", key])?;
    let value = output.trim();
    (!value.is_empty()
        && value.len() <= 80
        && value.bytes().all(|b| b == b' ' || b.is_ascii_graphic()))
    .then(|| value.to_owned())
}
fn positive(key: &str) -> Option<u64> {
    sysctl(key)?.parse().ok().filter(|n| *n > 0)
}
fn flag(key: &str) -> Option<bool> {
    match sysctl(key)?.as_str() {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

pub(super) fn apple_model(s: &str) -> bool {
    let Some((family, revision)) = s.split_once(',') else {
        return false;
    };
    let prefix = family.trim_end_matches(|c: char| c.is_ascii_digit());
    matches!(
        prefix,
        "Mac"
            | "Macmini"
            | "MacPro"
            | "MacBook"
            | "MacBookPro"
            | "MacBookAir"
            | "iMac"
            | "iMacPro"
            | "VirtualMac"
    ) && prefix.len() < family.len()
        && !revision.is_empty()
        && revision.bytes().all(|b| b.is_ascii_digit())
        && s.len() <= 28
}

fn cpu_name(s: &str) -> bool {
    if s.starts_with("Intel") {
        return s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ()@.-".contains(&b));
    }
    let Some(rest) = s
        .strip_prefix("Apple M")
        .or_else(|| s.strip_prefix("Apple A"))
    else {
        return false;
    };
    let (generation, tier) = rest.split_once(' ').unwrap_or((rest, ""));
    generation.len() <= 2
        && !generation.is_empty()
        && generation.bytes().all(|b| b.is_ascii_digit())
        && matches!(tier, "" | "Pro" | "Max" | "Ultra")
}

// With -r -n <node> -d 1, the selected node must occur exactly once.
// Reject a second root instead of combining fields from both of them.
fn one_node<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut roots = text
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("+-o "));
    let first = roots
        .next()?
        .split_ascii_whitespace()
        .next()?
        .split('@')
        .next()?;
    (first == name && roots.next().is_none()).then_some(text)
}
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut values = text.lines().filter_map(|line| {
        let (k, v) = line.trim().strip_prefix('"')?.split_once("\" = ")?;
        if k == key {
            Some(v)
        } else {
            None
        }
    });
    let v = values.next()?;
    if values.next().is_some() {
        return None;
    }
    v.strip_prefix('<')?.strip_suffix('>')
}
fn bytes(s: &str) -> Option<Vec<u8>> {
    if s.len() > 128 || s.is_empty() || s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let digit = |n: u8| (n as char).to_digit(16).map(|n| n as u8);
            Some((digit(pair[0])? << 4) | digit(pair[1])?)
        })
        .collect()
}
fn data_string(text: &str, key: &str) -> Option<String> {
    let v = field(text, key)?;
    let value = if let Some(s) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        s.to_owned()
    } else {
        let raw = bytes(v)?;
        let end = raw.iter().position(|&b| b == 0)?;
        if raw[end..].iter().any(|&b| b != 0) {
            return None;
        }
        String::from_utf8(raw[..end].to_vec()).ok()?
    };
    Some(value)
}
fn product_name(text: &str) -> Option<String> {
    // Firmware product description only. Never read a user-assigned computer name.
    let name = data_string(one_node(text, "product")?, "product-name")?;
    let family = name.split_once(" (").map_or(name.as_str(), |(s, _)| s);
    (matches!(
        family,
        "MacBook Air"
            | "MacBook Pro"
            | "Mac mini"
            | "Mac Studio"
            | "Mac Pro"
            | "iMac"
            | "MacBook Neo"
    ) && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ()-.,".contains(&b)))
    .then_some(name)
}
fn word(text: &str, key: &str) -> Option<String> {
    let value = data_string(text, key)?;
    (value.len() <= 32
        && !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b','))
    .then_some(value)
}
fn cell(text: &str, key: &str) -> Option<u64> {
    Some(u32::from_le_bytes(bytes(field(text, key)?)?.try_into().ok()?) as u64)
}
fn wide(text: &str, key: &str) -> Option<u64> {
    Some(u64::from_le_bytes(
        bytes(field(text, key)?)?.try_into().ok()?,
    ))
}
fn read_tree(h: &mut Hardware, root: &str, chosen: &str) {
    if let Some(root) = one_node(root, "device-tree") {
        h.tree_model = word(root, "model").filter(|s| apple_model(s));
        h.target = word(root, "target-type");
        h.platform = word(root, "platform-name");
    }
    if let Some(chosen) = one_node(chosen, "chosen") {
        h.chip = cell(chosen, "chip-id");
        h.board = cell(chosen, "board-id");
        h.dram_base = wide(chosen, "dram-base");
        h.dram_size = wide(chosen, "dram-size");
    }
}
fn nodes(tree: &str) -> Option<Vec<&'static str>> {
    // Names alone are observations, not proof of driver functionality.
    let allowed = [
        "aic",
        "ans",
        "ans-pcie",
        "dcp",
        "usb-drd0",
        "apcie0",
        "centauri-alpha",
        "wlan",
        "wifi",
    ];
    let mut found = Vec::new();
    let mut root = false;
    for line in tree.lines() {
        let Some((_, entry)) = line.split_once("+-o ") else {
            continue;
        };
        let name = entry.split(['@', ' ']).next()?;
        root |= name == "device-tree";
        if let Some(&known) = allowed.iter().find(|&&id| id == name) {
            if !found.contains(&known) {
                found.push(known);
            }
        }
    }
    found.sort_unstable();
    root.then_some(found)
}
pub(crate) fn identity() -> Hardware {
    let mut h = Hardware {
        version: sysctl("kern.osproductversion").filter(|s| {
            s.len() <= 24
                && s.split('.')
                    .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        }),
        arm64: flag("hw.optional.arm64"),
        vm: flag("kern.hv_vmm_present"),
        model: sysctl("hw.model").filter(|s| apple_model(s)),
        brand: sysctl("machdep.cpu.brand_string").filter(|s| cpu_name(s)),
        cores: positive("hw.physicalcpu"),
        ram: positive("hw.memsize"),
        ..Hardware::default()
    };
    // A translated x86 process sees 4 KiB pages even on a 16 KiB Mac.
    // Ask a native sysctl process about the machine, not this executable.
    h.page = if cfg!(target_arch = "x86_64") && h.arm64 == Some(true) {
        probe(
            "/usr/bin/arch",
            &["-arm64", "/usr/sbin/sysctl", "-n", "hw.pagesize"],
        )
        .and_then(|s| s.trim().parse().ok())
        .filter(|&n| n > 0)
    } else {
        positive("hw.pagesize")
    };
    read_tree(&mut h, &entry("device-tree"), &entry("chosen"));
    h.product = product_name(&entry("product"));
    h
}

fn entry(name: &str) -> String {
    probe(
        "/usr/sbin/ioreg",
        &[
            "-p",
            "IODeviceTree",
            "-r",
            "-n",
            name,
            "-d",
            "1",
            "-l",
            "-w",
            "0",
        ],
    )
    .unwrap_or_default()
}

fn topology() -> Option<String> {
    probe("/usr/sbin/ioreg", &["-p", "IODeviceTree", "-w", "0"])
}

pub fn detect() -> Hardware {
    let mut h = identity();
    h.nodes = topology().as_deref().and_then(nodes);
    h
}

#[path = "keyboard.rs"]
pub mod keyboard;

// A normal Mac-to-Mac USB data link names a peer, not its board.
// Keep this observation separate from every local compatibility decision.
pub fn usb_peer() -> Option<bool> {
    let report = probe(
        "/usr/sbin/ioreg",
        &["-p", "IOUSB", "-r", "-n", "Mac", "-d", "1", "-l", "-w", "0"],
    )?;
    peer(&report)
}
fn peer(report: &str) -> Option<bool> {
    if report.trim().is_empty() {
        return Some(false);
    }
    for device in report.split("+-o ").skip(1) {
        if device.split(['@', ' ']).next() != Some("Mac") {
            continue;
        }
        let contains = |s| device.lines().any(|line| line.trim() == s);
        if contains(r#""idVendor" = 1452"#) && contains(r#""USB Product Name" = "Mac""#) {
            return Some(true);
        }
    }
    None
}

#[cfg(test)]
#[path = "hardware_tests.rs"]
mod tests;
