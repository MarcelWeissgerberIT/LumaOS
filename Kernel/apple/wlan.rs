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

// T6050 / K116c. Nur ein geprüfter Beschreibungsblock wird an den
// privilegierten Kern übergeben. Weder PCIe-Konfiguration noch MMIO.
pub struct Path {
    io: u64,
    pci: u64,
    bridge: u64,
    dart: u64,
    control: u64,
    alpha: u64,
    beta: u64,
    map_control: u64,
    map_alpha: u64,
    map_beta: u64,
    duplicate: bool,
}
fn put_once(slot: &mut u64, n: u64, duplicate: &mut bool) {
    if *slot != 0 {
        *duplicate = true;
    } else {
        *slot = n;
    }
}
fn named(n: u64, s: u64) -> bool {
    exact(field!(n, b"name\0"), s)
}
fn compatible(n: u64, s: u64) -> bool {
    exact(field!(n, b"compatible\0"), s)
}
fn device(n: u64, s: u64) -> bool {
    exact(field!(n, b"device_type\0"), s)
}
fn link(endpoint: u64, mapper: u64, stream: u64) -> bool {
    if endpoint == 0
        || mapper == 0
        || !enabled(endpoint)
        || !enabled(mapper)
        || !device(endpoint, ptr!(b"pcie-device\0"))
        || !device(mapper, ptr!(b"dart-mapper\0"))
        || !compatible(mapper, ptr!(b"iommu-mapper\0"))
        || cell(field!(mapper, b"reg\0")) != stream
    {
        return false;
    }
    let id = cell(field!(endpoint, b"iommu-parent\0"));
    id > 0 && id < 0xffffffff && phandle(id) == mapper
}
fn tuples(prop: u64) -> u64 {
    let n = length(prop);
    if n == 0 || n > 24 * 256 {
        return 0;
    }
    let mut i = 0u64;
    let mut count = 0u64;
    while i < n {
        if n - i < 24 {
            return 0;
        }
        let p = value(prop) + i;
        let off = crate::adt::cell(p);
        let width = crate::adt::cell(p + 4);
        if width != 4 || off & 3 != 0 || off >= 4096 {
            return 0;
        }
        count = count + 1;
        i = i + 24;
    }
    count
}
// Eine 64-Bit-Adresse des lokalen Busses muss vollständig in genau
// einem ADT-Fenster liegen. Das Ergebnis ist nur eine Zahl, kein Zeiger.
fn translated(ranges: u64, regs: u64, id: u64) -> u64 {
    let n = length(ranges);
    if n > 24 * 128 || length(regs) < (id + 1) * 16 || length(regs) & 15 != 0 {
        return 0;
    }
    let at = value(regs) + 16 * id;
    let addr = crate::adt::wide(at);
    let extent = crate::adt::wide(at + 8);
    if extent == 0 || extent > 0x10000000 || addr & 0x3fff != 0 || extent & 0x3fff != 0 {
        return 0;
    }
    let mut found = 0u64;
    let mut offset = 0u64;
    while offset < n {
        if n - offset < 24 {
            return 0;
        }
        let p = value(ranges) + offset;
        let local = crate::adt::wide(p);
        let start = crate::adt::wide(p + 8);
        let len = crate::adt::wide(p + 16);
        if len > 0xffffffffffffffff - local {
            return 0;
        }
        if addr >= local && addr - local < len && extent <= len - (addr - local) {
            if found != 0 || !crate::inside(start, len, 0, crate::LIMIT) {
                return 0;
            }
            found = start + (addr - local);
        }
        offset = offset + 24;
    }
    found
}
impl Path {
    pub fn new() -> Self {
        Self {
            io: 0,
            pci: 0,
            bridge: 0,
            dart: 0,
            control: 0,
            alpha: 0,
            beta: 0,
            map_control: 0,
            map_alpha: 0,
            map_beta: 0,
            duplicate: false,
        }
    }
    pub fn record(&mut self, n: u64, parent: u64, depth: u64) {
        if depth == 1 && named(n, ptr!(b"arm-io\0")) {
            put_once(&mut self.io, n, &mut self.duplicate);
        } else if depth == 2 && parent == self.io {
            if named(n, ptr!(b"apcie0\0")) {
                put_once(&mut self.pci, n, &mut self.duplicate);
            }
            if named(n, ptr!(b"dart-apcie0\0")) {
                put_once(&mut self.dart, n, &mut self.duplicate);
            }
        } else if depth == 3 && parent == self.pci && named(n, ptr!(b"pci-bridge0\0")) {
            put_once(&mut self.bridge, n, &mut self.duplicate);
        } else if depth == 3 && parent == self.dart {
            if named(n, ptr!(b"mapper-apcie0-control\0")) {
                put_once(&mut self.map_control, n, &mut self.duplicate);
            }
            if named(n, ptr!(b"mapper-apcie0-alpha\0")) {
                put_once(&mut self.map_alpha, n, &mut self.duplicate);
            }
            if named(n, ptr!(b"mapper-apcie0-beta\0")) {
                put_once(&mut self.map_beta, n, &mut self.duplicate);
            }
        } else if depth == 4 && parent == self.bridge {
            if named(n, ptr!(b"centauri-control\0")) {
                put_once(&mut self.control, n, &mut self.duplicate);
            }
            if named(n, ptr!(b"centauri-alpha\0")) {
                put_once(&mut self.alpha, n, &mut self.duplicate);
            }
            if named(n, ptr!(b"centauri-beta\0")) {
                put_once(&mut self.beta, n, &mut self.duplicate);
            }
        }
    }
    pub fn complete(&self, chosen: u64, state: u64) -> u64 {
        if state != MATCH {
            return state;
        }
        let board = cell(field!(chosen, b"board-id\0"));
        let chip = cell(field!(chosen, b"chip-id\0"));
        if self.duplicate
            || board != 6
            || chip != 0x6050
            || !enabled(self.io)
            || !enabled(self.pci)
            || !enabled(self.bridge)
            || !enabled(self.dart)
            || !compatible(self.io, ptr!(b"arm-io,t6050\0"))
            || !device(self.io, ptr!(b"t6050-io\0"))
            || cell(field!(self.io, b"#address-cells\0")) != 2
            || cell(field!(self.io, b"#size-cells\0")) != 2
            || !compatible(self.pci, ptr!(b"apcie,t6050\0"))
            || !device(self.pci, ptr!(b"pci\0"))
            || !compatible(self.bridge, ptr!(b"apcie-bridge\0"))
            || !compatible(self.dart, ptr!(b"dart,t8110\0"))
            || !device(self.dart, ptr!(b"dart\0"))
            || !link(self.control, self.map_control, 1)
            || !link(self.alpha, self.map_alpha, 2)
            || !link(self.beta, self.map_beta, 3)
        {
            return REJECTED;
        }
        let a = tuples(field!(self.bridge, b"apcie-config-tunables\0"));
        let b = tuples(field!(self.bridge, b"pcie-rc-tunables\0"));
        let c = tuples(field!(self.bridge, b"pcie-rc-gen3-shadow-tunables\0"));
        let d = tuples(field!(self.bridge, b"pcie-rc-gen4-shadow-tunables\0"));
        let e = tuples(field!(self.bridge, b"pcie-rc-gen5-shadow-tunables\0"));
        let irq = field!(self.pci, b"interrupts\0");
        if a * b * c * d * e == 0
            || length(irq) < 4
            || length(irq) & 3 != 0
            || crate::adt::cell(value(irq)) != 1523
        {
            return REJECTED;
        }
        let ranges = field!(self.io, b"ranges\0");
        let regs = field!(self.pci, b"reg\0");
        let port = translated(ranges, regs, 16);
        let phy = translated(ranges, regs, 18);
        let router = translated(ranges, regs, 19);
        let dart = translated(ranges, field!(self.dart, b"reg\0"), 0);
        if port == 0
            || phy == 0
            || router == 0
            || dart == 0
            || port == phy
            || port == router
            || phy == router
            || port == dart
            || phy == dart
            || router == dart
        {
            return REJECTED;
        }
        let out = (&raw const crate::__report) as u64 + 3072;
        let name = ptr!(b"apple/centauri/k116c-ftab.bin\0");
        unsafe {
            use crate::phys::{put, write};
            write(out, (board << 16) | chip);
            write(out + 8, 27);
            write(out + 16, crate::adt::cell(value(irq)));
            write(out + 24, a + b + c + d + e);
            write(out + 32, port);
            write(out + 40, phy);
            write(out + 48, router);
            write(out + 56, dart);
            let mut k = 0u64;
            while byte(name + k) != 0 {
                put(out + 64 + k, byte(name + k));
                k = k + 1;
            }
        }
        MATCH
    }
}
