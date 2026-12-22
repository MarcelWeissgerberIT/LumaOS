//! PL011 UART1 at 115200 baud, 8N1, without hardware flow control.
//! CPU 0 polls the device. The console stays on UART0.
const BASE: u64 = 0x09040000;
pub const TIMEOUT: u64 = 256;

fn reg(off: u64) -> u64 {
    let v: u64;
    unsafe {
        asm!("ldr {0:w}, [{1}]",out(reg)v,in(reg)(BASE+off),options(nostack));
    }
    v
}
fn set(off: u64, value: u64) {
    unsafe {
        asm!("str {0:w}, [{1}]","dsb sy",in(reg)value,in(reg)(BASE+off),options(nostack));
    }
}
pub fn now() -> u64 {
    let t: u64;
    unsafe {
        asm!("isb","mrs {},cntpct_el0",out(reg)t,options(nostack));
    }
    t
}
pub fn until(seconds: u64) -> u64 {
    let hz: u64;
    unsafe {
        asm!("mrs {},cntfrq_el0",out(reg)hz,options(nostack));
    }
    now() + hz * seconds
}
pub fn configure() {
    set(0x30, 0); // Disable CR
    set(0x38, 0); // Mask interrupts
    set(0x44, 0x7ff);
    set(0x04, 0); // ECR
                  // APB 24 MHz / (16 * 115200) = 13 + 1/48, rounded to 13+1/64.
    set(0x24, 13);
    set(0x28, 1);
    set(0x2c, 0x70); // 8 bits, FIFO
    set(0x30, 0x301); // RXE, TXE and UARTEN
}
pub fn readable() -> bool {
    reg(0x18) & 16 == 0
}
pub fn send(c: u64, end: u64) -> bool {
    loop {
        if now() >= end || crate::browser::cooperate() {
            return false;
        }
        if reg(0x18) & 32 == 0 {
            set(0, c);
            return true;
        }
    }
}
pub fn take() -> u64 {
    let b = reg(0);
    if b & 0xf00 != 0 {
        set(0x04, 0);
        return TIMEOUT;
    }
    b & 255
}
pub fn recv(end: u64) -> u64 {
    while now() < end && !crate::browser::cooperate() {
        if readable() {
            return take();
        }
    }
    TIMEOUT
}
