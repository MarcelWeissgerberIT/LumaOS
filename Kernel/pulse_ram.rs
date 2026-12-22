//! Physical memory committed by LumaOS, sampled at CPU 0 safe points.
//! Each owner contributes once, in whole pages. EL0 aliases, virtual
//! windows, scratch capacity and unpopulated banks are not allocations.
use crate::memory::PAGE;
use crate::{app_abi::*, display, memory, pulse, storage, vault};

const STATE: u64 = pulse::BASE + 6 * PAGE;
const TOTAL: u64 = STATE;
const IMAGE: u64 = STATE + 8;
const GUI: u64 = STATE + 16;
const MODEL: u64 = STATE + 24;
const PRIVATE: u64 = STATE + 32;
const BURST: u64 = STATE + 40;
const TRANSFER: u64 = STATE + 48;
const POOL: u64 = memory::END - memory::BASE;
extern "C" {
    static __smp_end: u8;
    static __apps_start: u8;
    static __kernel_literals_end: u8;
    static __weights_start: u8;
    static __programs_end: u8;
}
fn get(at: u64) -> u64 {
    unsafe { memory::read(at) }
}
fn set(at: u64, n: u64) {
    unsafe { memory::write(at, n) }
}
fn pages(n: u64) -> u64 {
    (n + 4095) & 0xffff_ffff_ffff_f000
}

pub fn init(total: u64, gui: bool) {
    vault::clear(STATE, PAGE);
    set(TOTAL, total);
    let code = (&raw const __smp_end) as u64 - 0x4008_0000 - 4 * PAGE;
    let apps = (&raw const __kernel_literals_end) as u64 - (&raw const __apps_start) as u64;
    let weights = (&raw const __programs_end) as u64 - (&raw const __weights_start) as u64;
    set(IMAGE, code + pages(apps) + pages(weights));
    if gui {
        // Screen, compositor, wallpaper, blur and its subsampled grid.
        let frame = display::layout();
        let surfaces = pages(frame.width * frame.height * 4)
            + 3 * pages(display::WIDTH * display::HEIGHT * 4)
            + pages(170 * 96 * 4);
        let atlas = pages(2720 * 1530 * 4);
        let evening = if crate::paint::has_evening() {
            atlas
        } else {
            0
        };
        let preview = if get(0xc300d038) == 1 {
            pages(1344 * 756 * 3)
        } else {
            0
        };
        set(GUI, surfaces + atlas + evening + preview);
    }
}
pub fn full_surface(bytes: u64, active: bool) {
    let n = pages(bytes);
    let used = get(GUI);
    set(GUI, if active { used + n } else { used - n });
}
pub fn total() -> u64 {
    get(TOTAL)
}
pub fn model(n: u64) {
    set(MODEL, n);
}

// ELF segments and anonymous pages have separate physical backing. Stack
// and table pages are charged to Frames. The package transfer area is
// released before being repurposed as backing for a large process.
fn track() {
    let n = get(PRIVATE) + get(TRANSFER);
    if n > get(BURST) {
        set(BURST, n);
    }
}
pub fn image(size: u64) {
    set(TRANSFER, pages(size));
    track();
}
pub fn allocate(bytes: u64) {
    set(PRIVATE, get(PRIVATE) + bytes);
    crate::pulse_resources::external_peak();
    track();
}
pub fn private_bytes() -> u64 {
    get(PRIVATE)
}
pub fn release(bytes: u64) {
    let n = get(PRIVATE);
    set(PRIVATE, if bytes > n { 0 } else { n - bytes });
}
pub fn end_process() {
    set(PRIVATE, 0);
    set(TRANSFER, 0);
}
fn devices() -> u64 {
    // Display/import page, four boot request pages (c300c000..c300ffff)
    // plus the block and serial device state. The storage queue and
    // 128 KiB DMA buffer are committed only for a mounted drive.
    let mut n = 7 * PAGE + crate::net::ram_bytes() + crate::browser::ram_bytes();
    if storage::online() {
        n = n + 3 * PAGE + 0x20000;
    }
    if crate::wifi::online() {
        n = n + PAGE + 65536;
    }
    if get(GUI) != 0 {
        let count = get(0xc2800000);
        if count <= 4 {
            n = n + PAGE + count * 4 * PAGE;
        }
    }
    n
}
pub struct Snapshot {
    pub kernel: u64,
    pub frames: u64,
    pub graphics: u64,
    pub models: u64,
    pub files: u64,
    pub db: u64,
    pub drivers: u64,
    pub external: u64,
    pub used: u64,
    pub reserved: u64,
}
pub fn snapshot(free: u64) -> Snapshot {
    let graphics = get(GUI);
    // Jobs, dialog, LumaFLY, Studio and its window projections, Pulse.
    // The desktop also owns the one reusable browser-sized restart checkpoint.
    let kernel = get(IMAGE)
        + (1 + 1 + 2 + 7 + 10) * PAGE
        + if graphics != 0 {
            crate::app_abi::WEB_BUFFER * PAGE
        } else {
            0
        };
    let frames = POOL - free * PAGE;
    let models = pages(crate::program::gguf()) + get(MODEL);
    // The exFAT RAM volume remains mounted for the in-kernel model
    // service even if a separate persistent volume is also present.
    // Cache, per-file revision and (on a classic drive) lifetime table.
    let cache = if storage::online() {
        storage::PREFIX + PAGE + if crate::lumafs::encrypted() { 0 } else { PAGE }
    } else {
        0
    };
    let files = crate::exfat::SIZE + cache + vault::ram_bytes();
    let db = crate::lumadb::ram_bytes();
    let drivers = devices();
    let external = get(PRIVATE) + get(TRANSFER);
    let used = kernel + frames + graphics + models + files + db + drivers + external;
    let assigned = used + free * PAGE;
    let reserved = if total() >= assigned {
        total() - assigned
    } else {
        0
    };
    Snapshot {
        kernel,
        frames,
        graphics,
        models,
        files,
        db,
        drivers,
        external,
        used,
        reserved,
    }
}
pub fn sample(peak_frames: u64) -> u64 {
    // Between two safe points capture transient frame and ELF pressure.
    let extra = get(BURST);
    set(BURST, get(PRIVATE) + get(TRANSFER));
    let s = snapshot((POOL >> 12) - peak_frames);
    s.used - s.external + extra
}
pub fn project(d: u64, free: u64) {
    let s = snapshot(free);
    set(d + PULSE_RAM_TOTAL, total());
    set(d + PULSE_RAM_USED, s.used);
    set(d + PULSE_RAM_RESERVED, s.reserved);
}
