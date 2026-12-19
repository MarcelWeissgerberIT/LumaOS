//! Rein lesende Erkennung des WLAN-Pfads im bereits geprüften Apple Device Tree.
//! Status 3 bedeutet, dass die Beschreibung zum beobachteten N1-Profil passt.
//! Kein PCI-Zugriff, kein DMA, kein Firmwarestart und keine Funkfreigabe.
use super::adt::{byte, length, phandle, property, value};

const ABSENT: u64 = 0;
const CONTROL: u64 = 1;
const PARTIAL: u64 = 2;
const MATCH: u64 = 3;
const REJECTED: u64 = 4;

macro_rules! ptr {
    ($s:literal) => {
        $s as *const _ as u64
    };
}
macro_rules! field {
    ($node:expr,$name:literal) => {
        property($node, ptr!($name))
    };
}

// Vergleiche einen einzelnen NUL-terminierten String, einschließlich des
// Terminators. Weder Präfixe noch weitere Listeneinträge genügen.
fn exact(prop: u64, text: u64) -> bool {
    if prop == 0 {
        return false;
    }
    let n = length(prop);
    let at = value(prop);
    let mut i = 0u64;
    while i < n {
        let c = byte(text + i);
        if byte(at + i) != c {
            return false;
        }
        if c == 0 {
            return i + 1 == n;
        }
        i = i + 1;
    }
    false
}

// Nur 32-Bit-Zellen aus diesem Profil. Eine fehlende oder abgeschnittene
// Eigenschaft ergibt einen Sentinel außerhalb des Wertebereichs.
fn cell(prop: u64) -> u64 {
    if prop == 0 || length(prop) != 4 {
        return 0x100000000;
    }
    let p = value(prop);
    byte(p) | (byte(p + 1) << 8) | (byte(p + 2) << 16) | (byte(p + 3) << 24)
}

fn enabled(node: u64) -> bool {
    let status = field!(node, b"status\0");
    status == 0 || exact(status, ptr!(b"okay\0")) || exact(status, ptr!(b"ok\0"))
}

fn mapper_matches(node: u64) -> bool {
    enabled(node)
        && exact(field!(node, b"name\0"), ptr!(b"mapper-apcie0-alpha\0"))
        && exact(field!(node, b"device_type\0"), ptr!(b"dart-mapper\0"))
        && exact(field!(node, b"compatible\0"), ptr!(b"iommu-mapper\0"))
        && cell(field!(node, b"reg\0")) == 2
}

pub fn inspect(node: u64) -> u64 {
    let name = field!(node, b"name\0");
    if exact(name, ptr!(b"centauri\0"))
        && exact(field!(node, b"device_type\0"), ptr!(b"centauri\0"))
        && enabled(node)
    {
        return CONTROL;
    }
    if !exact(name, ptr!(b"centauri-alpha\0")) {
        return ABSENT;
    }
    if !enabled(node) || !exact(field!(node, b"device_type\0"), ptr!(b"pcie-device\0")) {
        return REJECTED;
    }
    let built_in = field!(node, b"built-in\0");
    let unit = field!(node, b"network-interface-unit-en\0");
    let iommu = field!(node, b"iommu-parent\0");
    if built_in == 0 || unit == 0 || iommu == 0 {
        return PARTIAL;
    }
    let handle = cell(iommu);
    if length(built_in) != 0 || cell(unit) != 0 || handle == 0 || handle >= 0xffffffff {
        return REJECTED;
    }
    // Ein phandle ist nur innerhalb genau dieses Startbaums gültig. Der
    // ADT-Leser liefert bei Mehrdeutigkeit oder fehlendem Ziel 0.
    let mapper = phandle(handle);
    if mapper == 0 || mapper == node || !mapper_matches(mapper) {
        return REJECTED;
    }
    MATCH
}

pub fn label(state: u64) -> u64 {
    match state {
        ABSENT => ptr!(b"NO CENTAURI-ALPHA NODE / OFFLINE\0"),
        CONTROL => ptr!(b"CENTAURI CONTROL ONLY / OFFLINE\0"),
        PARTIAL => ptr!(b"CENTAURI-ALPHA INCOMPLETE / OFFLINE\0"),
        MATCH => ptr!(b"N1 CENTAURI-ALPHA / RADIO OFFLINE\0"),
        _ => ptr!(b"CENTAURI-ALPHA REJECTED / OFFLINE\0"),
    }
}

// Ein eindeutiger WLAN-Pfad ist erforderlich. Ein weiterer Alpha-Kandidat
// darf einen abweichenden oder schon erkannten Eintrag nicht verdecken.
pub fn merge(previous: u64, current: u64) -> u64 {
    if previous >= PARTIAL && current >= PARTIAL {
        REJECTED
    } else if current > previous {
        current
    } else {
        previous
    }
}
