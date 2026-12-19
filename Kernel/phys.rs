// Nur für Adressen aus dem privilegierten Direktmapping. Die Assemblerzugriffe
// dienen zugleich als Compilerbarriere bei Änderungen an aktiven Tabellen.
#[inline(always)]
pub unsafe fn read(addr: u64) -> u64 {
    let value: u64;
    asm!("ldr {}, [{}]",out(reg)value,in(reg)addr,options(nostack,preserves_flags));
    value
}
#[inline(always)]
pub unsafe fn write(addr: u64, value: u64) {
    asm!("str {}, [{}]",in(reg)value,in(reg)addr,options(nostack,preserves_flags));
}

#[inline(always)]
pub unsafe fn byte(addr: u64) -> u64 {
    let v: u64;
    asm!("ldrb {0:w}, [{1}]", out(reg)v, in(reg)addr, options(nostack,preserves_flags));
    v
}

#[inline(always)]
pub unsafe fn put(addr: u64, value: u64) {
    asm!("strb {0:w}, [{1}]", in(reg)value, in(reg)addr, options(nostack,preserves_flags));
}
