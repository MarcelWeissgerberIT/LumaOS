//! Final leaf for a newly created document. The Files app and the agent
//! run in separate address spaces and must agree before checking conflicts.
fn byte(p: u64) -> u64 {
    unsafe { *(p as *const u8) as u64 }
}
fn put(p: u64, c: u64) {
    unsafe {
        *(p as *mut u8) = c as u8;
    }
}

// Reserve len + 4 bytes, including the terminator. Report oversize names
// intact so callers can reject them without ever truncating a user's stem.
pub fn proposed_name(name: u64, len: u64, out: u64) -> u64 {
    let mut dot = len;
    let mut i = 0u64;
    while i < len {
        let c = byte(name + i);
        if c == 46 {
            dot = i;
        }
        put(out + i, c);
        i = i + 1;
    }
    if dot > 0
        && (dot == len
            || (dot + 4 == len
                && (byte(name + dot + 1) | 32) == 116
                && (byte(name + dot + 2) | 32) == 120
                && (byte(name + dot + 3) | 32) == 116))
    {
        put(out + dot, 46);
        put(out + dot + 1, 109);
        put(out + dot + 2, 100);
        i = dot + 3;
    }
    put(out + i, 0);
    i
}
