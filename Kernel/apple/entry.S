// Apple-Übergabe. Alle Verweise sind PC-relativ, keine Fixups zur Laufzeit.
.section .text.head,"ax"
.global _start
resume:
    b stop                 // Kein Resume-Protokoll in diesem frühen Kern.
.balign 64
_start:
    msr daifset, #15
    msr spsel, #1
    mrs x1, CurrentEL
    mov x20,x1
    adr x2,vectors
    cmp x1,#4
    b.eq enter_el1
    cmp x1,#8
    b.ne stop
    adr x3,vectors_el2
    msr vbar_el2,x3
    mrs x3,sctlr_el2
    tbnz x3,#0,stop
    // Kein Hypervisor. AArch64 in EL1, SVC aus EL0 wird an EL1 geliefert.
    mov x3,#0x80000000
    msr hcr_el2,x3
    isb
    mrs x3,hcr_el2
    mov x4,#3
    mov x5,#0x0800
    movk x5,#0x30d0,lsl #16
    tbz x3,#34,normal_el2
    // Bei festem VHE besitzen die EL1-Register andere EL2-Aliase.
    lsl x4,x4,#10
    msr S3_5_C1_C0_0,x5      // SCTLR_EL12
    b grant_clock
normal_el2:
    msr sctlr_el1,x5
grant_clock:
    msr cnthctl_el2,x4
    msr cntvoff_el2,xzr
    adr x3,enter_el1
    msr elr_el2,x3
    mov x3,#0x3c5
    msr spsr_el2,x3
    isb
    eret
enter_el1:
    msr vbar_el1,x2
    isb
    mrs x3,sctlr_el1
    tbnz x3,#0,stop
    msr cpacr_el1,xzr
    msr cntkctl_el1,xzr
    isb
    adr x2, __stack_top
    mov sp, x2
    adr x2, __data
    adr x3, __stack_bottom
3:  stp xzr,xzr,[x2],#16
    cmp x2,x3
    b.lo 3b
    lsr x1, x20, #2
    adr x2, __image
    adrp x3, __data_end
    add x3,x3,:lo12:__data_end
    adr x4, __report
    bl apple_main
    mov x1, x0
    b finish

// Ein unerwarteter Trap aus EL1 darf niemals den EL0-Rückweg oder
// dessen EL1-Stackframe verwenden. Die EL2-Vektoren benötigen keinen Stack.
.balign 2048
vectors_el2:
.rept 16
    b trapped
    .balign 128
.endr

.balign 2048
vectors:
.rept 8
    b trapped
    .balign 128
.endr
    b from_user
    .balign 128
.rept 7
    b trapped
    .balign 128
.endr

trapped:
    msr daifset,#15
    mov x1,#0xee
    mrs x2,CurrentEL
    cmp x2,#8
    b.eq 4f
    mrs x2,esr_el1
    mrs x3,elr_el1
    b 5f
4:  mrs x2,esr_el2
    mrs x3,elr_el2
5:  adr x4,__report
    stp x2,x3,[x4,#96]
    b finish

.global fail
fail:
    mov x1,x0
finish:
    adr x4,__report
    str x1,[x4,#8]
    dsb sy
    mov w2, #0x554c
    movk w2, #0x414d,lsl #16
    str x2,[x4]
    dsb sy
stop:
    wfe
    b stop

// Kontext liegt im ausschließlich privilegierten Teil des Abbilds.
// x0..x30, sp, pc, nzcv, tls, esr, far. Kein SIMD- oder FP-Zugriff.
.text
.global dispatch
dispatch:
    stp x19,x20,[sp,#-128]!
    stp x21,x22,[sp,#16]
    stp x23,x24,[sp,#32]
    stp x25,x26,[sp,#48]
    stp x27,x28,[sp,#64]
    stp x29,x30,[sp,#80]
    mrs x9,tpidr_el0
    stp x0,x9,[sp,#96]
    ldr x2,[x0,#248]
    msr sp_el0,x2
    ldp x2,x3,[x0,#256]
    msr elr_el1,x2
    and x3,x3,#0xf0000000
    orr x3,x3,#0x3c0
    msr spsr_el1,x3
    ldr x2,[x0,#272]
    msr tpidr_el0,x2
    msr tpidrro_el0,xzr
    clrex
    ldp x2,x3,[x0,#16]
    ldp x4,x5,[x0,#32]
    ldp x6,x7,[x0,#48]
    ldp x8,x9,[x0,#64]
    ldp x10,x11,[x0,#80]
    ldp x12,x13,[x0,#96]
    ldp x14,x15,[x0,#112]
    ldp x16,x17,[x0,#128]
    ldp x18,x19,[x0,#144]
    ldp x20,x21,[x0,#160]
    ldp x22,x23,[x0,#176]
    ldp x24,x25,[x0,#192]
    ldp x26,x27,[x0,#208]
    ldp x28,x29,[x0,#224]
    ldr x30,[x0,#240]
    ldp x0,x1,[x0]
    eret
from_user:
    stp x0,x1,[sp,#112]
    clrex
    ldr x0,[sp,#96]
    stp x2,x3,[x0,#16]
    stp x4,x5,[x0,#32]
    stp x6,x7,[x0,#48]
    stp x8,x9,[x0,#64]
    stp x10,x11,[x0,#80]
    stp x12,x13,[x0,#96]
    stp x14,x15,[x0,#112]
    stp x16,x17,[x0,#128]
    stp x18,x19,[x0,#144]
    stp x20,x21,[x0,#160]
    stp x22,x23,[x0,#176]
    stp x24,x25,[x0,#192]
    stp x26,x27,[x0,#208]
    stp x28,x29,[x0,#224]
    mrs x2,sp_el0
    stp x30,x2,[x0,#240]
    mrs x2,elr_el1
    mrs x3,spsr_el1
    stp x2,x3,[x0,#256]
    mrs x2,tpidr_el0
    mrs x3,esr_el1
    stp x2,x3,[x0,#272]
    mrs x2,far_el1
    str x2,[x0,#288]
    ldp x2,x3,[sp,#112]
    stp x2,x3,[x0]
    ldr x9,[sp,#104]
    msr tpidr_el0,x9
    ldp x29,x30,[sp,#80]
    ldp x27,x28,[sp,#64]
    ldp x25,x26,[sp,#48]
    ldp x23,x24,[sp,#32]
    ldp x21,x22,[sp,#16]
    ldp x19,x20,[sp],#128
    ret

.global wait_until
wait_until:
    mrs x1,S3_0_C0_C6_2        // ID_AA64ISAR2_EL1.WFxT
    and x1,x1,#15
    cmp x1,#2
    b.lo spin
.arch armv8.7-a
    wfet x0
    ret
.arch armv8-a
spin:
    yield
    ret

// Getrennte EL0-Seite. Kein eingebetteter Zeiger auf Kernelspeicher.
.section .service,"ax"
.global denied_read, denied_write, denied_exec, denied_call, denied_fp
denied_read:
    ldr x1,[x0]
    brk #0
denied_write:
    str x1,[x0]
    brk #0
denied_exec:
    br x0
denied_call:
    svc #99
    brk #0
denied_fp:
    fmov d0,xzr
    brk #0

// Der gespeicherte Stackwert, das Register x19 und das TLS-Register
// müssen nach jeder Wiederaufnahme zum selben Prozess gehören.
.macro checkpoint
    ldr x9,[sp]
    mrs x10,tpidr_el0
    cmp x9,x19
    b.ne mismatch
    cmp x10,x19
    b.ne mismatch
    add x19,x19,#1
    str x19,[sp]
    msr tpidr_el0,x19
.endm
.global clock_start, clock_resume
clock_start:
    checkpoint
    udiv x0,x0,x1
    svc #6
clock_resume:
    b clock_start
mismatch:
    brk #1

// Ausgabe als genau acht ASCII-Zeichen der seit Dienststart
// verstrichenen Zeit. Die Stunden beginnen nach 100 Stunden bei null.
.macro pair value, shift
    udiv x6,\value,x5
    msub x7,x6,x5,\value
    add x6,x6,#48
    add x7,x7,#48
    orr x6,x6,x7,lsl #8
    orr x8,x8,x6,lsl #\shift
.endm
.global format_start, format_resume
format_start:
    checkpoint
    mov x1,#60
    udiv x2,x0,x1
    msub x3,x2,x1,x0
    udiv x4,x2,x1
    msub x2,x4,x1,x2
    mov x5,#100
    udiv x6,x4,x5
    msub x4,x6,x5,x4
    mov x5,#10
    mov x8,#58
    lsl x8,x8,#16
    mov x9,#58
    orr x8,x8,x9,lsl #40
    pair x4,0
    pair x2,24
    pair x3,48
    mov x0,x8
    svc #7
format_resume:
    b format_start

// rustc fasst die Nullinitialisierung größerer Strukturen zusammen.
// Freistehende Umsetzung mit unverändertem Rückgabewert in x0.
.text
.global memset
memset:
    mov x3,x0
    cbz x2,2f
1:  strb w1,[x3],#1
    subs x2,x2,#1
    b.ne 1b
2:  ret
