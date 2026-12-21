//! The one simulated Apple boot target. Shared by the freestanding
//! entry point and the separate macOS compatibility checker.
pub const MODEL: &[u8; 9] = b"Mac17,10\0";
pub const TARGET: &[u8; 6] = b"K116c\0";
pub const PLATFORM: &[u8; 6] = b"t6050\0";
pub const CHIP: u64 = 0x6050;
pub const BOARD: u64 = 6;
pub const LIMIT: u64 = 1u64 << 42;
pub const PAGE: u64 = 16384;

pub fn aligned(address: u64) -> bool {
    address & (PAGE - 1) == 0
}

pub fn dram(base: u64, size: u64) -> bool {
    aligned(base) && aligned(size) && base < LIMIT && size > 0 && size <= LIMIT - base
}
