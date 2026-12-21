//! Bring up the J713 boot core before the first framebuffer write. Use only
//! architectural EL1 controls. Leave Apple-private state and caches to firmware.
use crate::phys::write;
mod contract;

fn counter() -> u64 {
    let value: u64;
    unsafe {
        asm!("isb", "mrs {},cntvct_el0", out(reg)value, options(nostack));
    }
    value
}

pub fn prepare(midr: u64, report: u64) -> bool {
    let mpidr: u64;
    let mmfr0: u64;
    let pfr0: u64;
    let hz: u64;
    let el: u64;
    let daif: u64;
    let before: u64;
    unsafe {
        asm!(
            "mrs {},mpidr_el1", "mrs {},id_aa64mmfr0_el1", "mrs {},id_aa64pfr0_el1",
            "mrs {},cntfrq_el0", "mrs {},currentel", "mrs {},daif", "mrs {},sctlr_el1",
            out(reg)mpidr, out(reg)mmfr0, out(reg)pfr0, out(reg)hz, out(reg)el,
            out(reg)daif, out(reg)before, options(nostack)
        );
    }
    let kind = contract::identify(midr, mpidr);
    if kind == 0 || !contract::supported(mmfr0, pfr0, hz, el, daif, before) {
        return false;
    }

    // Clear inherited EL0 thread state. This core polls the architectural
    // counter, so both local timer outputs stay disabled. Keep all existing
    // SCTLR settings and add stack alignment checks and write-implies-XN.
    let requested = before | contract::PROTECTION;
    let after: u64;
    let physical: u64;
    let virtual_timer: u64;
    let access: u64;
    let fp: u64;
    let thread: u64;
    let thread_ro: u64;
    unsafe {
        asm!(
            "msr tpidr_el0,xzr", "msr tpidrro_el0,xzr",
            "msr cntp_ctl_el0,xzr", "msr cntv_ctl_el0,xzr",
            "dsb sy", "msr sctlr_el1,{}", "isb",
            "mrs {},sctlr_el1", "mrs {},cntp_ctl_el0", "mrs {},cntv_ctl_el0",
            "mrs {},cntkctl_el1", "mrs {},cpacr_el1",
            "mrs {},tpidr_el0", "mrs {},tpidrro_el0",
            in(reg)requested, out(reg)after, out(reg)physical, out(reg)virtual_timer,
            out(reg)access, out(reg)fp, out(reg)thread, out(reg)thread_ro, options(nostack)
        );
    }
    // Entry has already restricted direct EL0 access to timers and FP/SIMD.
    // ISTATUS is unspecified with ENABLE clear. Check only the enable bits.
    if after != requested
        || (physical | virtual_timer) & 1 != 0
        || access & 0x303 != 0
        || fp & 0x30_0000 != 0
        || thread != 0
        || thread_ro != 0
    {
        return false;
    }

    // A nonzero CNTFRQ alone does not demonstrate a working counter. Never
    // enter an idle state or wait indefinitely for a missing clock.
    let start = counter();
    let mut attempts = 0u64;
    while attempts < 65536 {
        let now = counter();
        if now > start {
            unsafe {
                write(report + 384, kind);
                write(report + 392, midr);
                write(report + 400, mpidr & contract::AFFINITY);
                write(report + 408, mmfr0);
                write(report + 416, hz);
                write(report + 424, before);
                write(report + 432, after);
                write(report + 440, now - start);
            }
            return true;
        }
        attempts = attempts + 1;
    }
    false
}
