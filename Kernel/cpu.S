// LumaOS. AArch64 EL1h auf QEMU virt, GICv2 oder GICv3, ohne EL2/EL3.
// Der Kontext und der Kernelstack bleiben zu jeder Zeit nur für EL1 zugänglich.
// Die Geräteadressen müssen in EL1 als Device-Speicher erreichbar sein.
.text
.equ GICD, 0x4fe00000 // EL1-Alias unter allen TTBR0-Bäumen
.equ GICC, 0x4fe10000
.equ TIMER_ID, 30
.equ TIMER_BIT, (1 << TIMER_ID)
.equ VTIMER_ID, 27
.equ VTIMER_BIT, (1 << VTIMER_ID)
.equ GICR_SGI, 0x4feb0000       // 0x080a0000 + SGI/PPI page via the EL1 alias

// 16 Einträge zu je 128 Byte. Bei einem fatalen Fehler ist x3 der Index 0..15.
.macro failed_slot number
    mov x3, #\number
    b .Lfatal
    .balign 128
.endm

.balign 2048
.Lvectors:
    failed_slot 0
    failed_slot 1
    failed_slot 2
    failed_slot 3
    failed_slot 4
    failed_slot 5
    failed_slot 6
    failed_slot 7
    b .Lsync
    .balign 128
    b .Lirq
    .balign 128
    failed_slot 10
    failed_slot 11
    failed_slot 12
    failed_slot 13
    failed_slot 14
    failed_slot 15

.Lfatal:
    msr daifset, #0xf
    mrs x0, esr_el1
    mrs x1, far_el1
    mrs x2, elr_el1
    b fatal_exception

.global vectors_init
.type vectors_init, %function
vectors_init:
    msr daifset, #0xf
    // The launcher selects GICv3 for HVF. Access the boot word before
    // enabling translation. TPIDR_EL1 holds this CPU's redistributor SGI
    // page, or zero on GICv2. No EL0 page is consulted on interrupt entry.
    mov x9, #0xd070
    movk x9, #0xc300, lsl #16
    ldr x9, [x9]
    cmp x9, #3
    mrs x10, mpidr_el1
    and x10, x10, #0xff
    mov x9, #GICR_SGI
    add x9, x9, x10, lsl #17
    csel x9, x9, xzr, eq
    msr tpidr_el1, x9
    adr x9, .Lvectors
    msr vbar_el1, x9
    isb
    // FPEN=01 erlaubt FP/SIMD nur in EL1. EL0 darf weder DAIF noch Timer ändern.
    mrs x9, cpacr_el1
    bic x9, x9, #(3 << 20)
    orr x9, x9, #(1 << 20)
    msr cpacr_el1, x9
    msr cntkctl_el1, xzr
    mrs x9, sctlr_el1
    bic x9, x9, #(1 << 9)       // UMA=0
    msr sctlr_el1, x9
    isb
    ret
.size vectors_init, .-vectors_init

.macro disarm
    mov x9, #2                 // IMASK=1, ENABLE=0
    msr cntp_ctl_el0, x9
    isb
.endm

.global timer_stop
.type timer_stop, %function
timer_stop:
    mrs x10, tpidr_el1
    cbnz x10, .Lvstop
    disarm
    ret
.Lvstop:
    mov x9, #2
    msr cntv_ctl_el0, x9
    isb
    ret
.size timer_stop, .-timer_stop

// Einmal auf CPU 0 vor CPU_ON. Später darf keine CPU den Distributor anhalten.
.global gic_init
.type gic_init, %function
gic_init:
    mov x10, #GICD
    mrs x9, tpidr_el1
    mov w11, #1
    cbz x9, 1f
    mov w11, #0x13             // GICv3 ARE and Group 1 forwarding
1:  str w11, [x10]             // GICD_CTLR
    dsb sy
    isb
    // Login may sleep before the first EL0 task initializes its timer.
    b timer_init
.size gic_init, .-gic_init

// GICC sowie die GICD-Register für PPIs sind pro CPU separat vorhanden.
.global timer_init
.type timer_init, %function
timer_init:
    mrs x10, tpidr_el1
    cbnz x10, .Ltimer_v3
    disarm
    mov x10, #GICD
    mov x11, #GICC
    mov w12, #TIMER_BIT
    str w12, [x10, #0x180]     // ICENABLER0
    dsb sy
    str w12, [x10, #0x280]     // ICPENDR0
    mov w13, #0x80
    strb w13, [x10, #(0x400 + TIMER_ID)]
    mov w13, #0xff
    str w13, [x11, #4]         // GICC_PMR
    str w12, [x10, #0x100]     // ISENABLER0, PPI 30 ist pegelgesteuert
    dsb sy
    mov w13, #1
    str w13, [x11]             // GICC_CTLR, EOI deaktiviert die IRQ zugleich
    dsb sy
    isb
    ret
.Ltimer_v3:
    // HVF delivers the architectural virtual timer as PPI 27. The
    // redistributor has a private 128 KiB frame per CPU on QEMU virt.
    mov x9, #2
    msr cntv_ctl_el0, x9
    isb
    sub x11, x10, #0x10000
    ldr w12, [x11, #0x14]
    bic w12, w12, #2
    str w12, [x11, #0x14]
    mov w13, #0x10000
1:  ldr w12, [x11, #0x14]
    tbz w12, #2, 2f
    subs w13, w13, #1
    b.ne 1b
    brk #0x3001                // GICR_WAKER.ChildrenAsleep did not clear
2:  mov w12, #VTIMER_BIT
    str w12, [x10, #0x180]
    dsb sy
    str w12, [x10, #0x280]
    ldr w13, [x10, #0x80]
    orr w13, w13, w12
    str w13, [x10, #0x80]
    mov w13, #0x80
    strb w13, [x10, #(0x400 + VTIMER_ID)]
    str w12, [x10, #0x100]
    dsb sy
    mov x13, #1
    msr icc_sre_el1, x13
    isb
    msr icc_ctlr_el1, xzr     // EOIR acknowledges and deactivates
    mov x12, #0xff
    msr icc_pmr_el1, x12
    msr icc_igrpen1_el1, x13
    isb
    ret
.size timer_init, .-timer_init

// Called only in EL1 with IRQs masked. WFI wakes on a pending timer.
.global timer_idle
.type timer_idle, %function
timer_idle:
    mrs x10, tpidr_el1
    cbnz x10, .Lidle_v3
    msr cntp_tval_el0, x0
    mov x9, #1
    msr cntp_ctl_el0, x9
    isb
    wfi
    disarm
    mov x10, #GICD
    mov w9, #TIMER_BIT
    b .Lidle_clear
.Lidle_v3:
    msr cntv_tval_el0, x0
    mov x9, #1
    msr cntv_ctl_el0, x9
    isb
    wfi
    mov x9, #2
    msr cntv_ctl_el0, x9
    isb
    mov w9, #VTIMER_BIT
.Lidle_clear:
    str w9, [x10, #0x280]
    dsb sy
    ret
.size timer_idle, .-timer_idle

// EL1-Frame: x19..x30, Kontextadresse, TLS, TLS-RO, SP_EL0 und zwei
// freie Slots für x0/x1 beim Rücksprung. SP_EL1 bleibt in EL0 unverändert.
.global run_user
.type run_user, %function
run_user:
    msr daifset, #0xf
    stp x19, x20, [sp, #-144]!
    stp x21, x22, [sp, #16]
    stp x23, x24, [sp, #32]
    stp x25, x26, [sp, #48]
    stp x27, x28, [sp, #64]
    stp x29, x30, [sp, #80]
    mrs x9, tpidr_el0
    stp x0, x9, [sp, #96]
    mrs x10, tpidrro_el0
    mrs x11, sp_el0
    stp x10, x11, [sp, #112]

    ldr x2, [x0, #248]
    msr sp_el0, x2
    ldp x2, x3, [x0, #256]
    msr elr_el1, x2
    // Nur NZCV und D/A/F aus dem Kontext. EL0t erzwingen und IRQ zulassen.
    mov x4, #0x340
    movk x4, #0xf000, lsl #16
    and x3, x3, x4
    msr spsr_el1, x3
    ldr x2, [x0, #272]
    msr tpidr_el0, x2
    msr tpidrro_el0, xzr
    clrex

    // Die Deadline in x1 bleibt auch nach SVC und Scheininterrupts unverändert.
    mrs x3, tpidr_el1
    cbnz x3, .Larm_v3
    msr cntp_cval_el0, x1
    mov x3, #1
    msr cntp_ctl_el0, x3
    b .Larmed
.Larm_v3:
    // Deadlines come from CNTPCT. Convert remaining ticks to the virtual
    // counter without assuming equal epochs, saturating expired deadlines.
    mrs x3, cntpct_el0
    subs x3, x1, x3
    csel x3, x3, xzr, hs
    mrs x4, cntvct_el0
    add x3, x3, x4
    msr cntv_cval_el0, x3
    mov x3, #1
    msr cntv_ctl_el0, x3
.Larmed:
    isb

    ldp x2, x3, [x0, #16]
    ldp x4, x5, [x0, #32]
    ldp x6, x7, [x0, #48]
    ldp x8, x9, [x0, #64]
    ldp x10, x11, [x0, #80]
    ldp x12, x13, [x0, #96]
    ldp x14, x15, [x0, #112]
    ldp x16, x17, [x0, #128]
    ldp x18, x19, [x0, #144]
    ldp x20, x21, [x0, #160]
    ldp x22, x23, [x0, #176]
    ldp x24, x25, [x0, #192]
    ldp x26, x27, [x0, #208]
    ldp x28, x29, [x0, #224]
    ldr x30, [x0, #240]
    ldp x0, x1, [x0]
    eret
.size run_user, .-run_user

.Lsync:
    stp x0, x1, [sp, #128]
    mov x1, #0
    b .Lsave
.Lirq:
    stp x0, x1, [sp, #128]
    mov x1, #1
.Lsave:
    msr daifset, #0xf
    clrex
    ldr x0, [sp, #96]
    stp x2, x3, [x0, #16]
    stp x4, x5, [x0, #32]
    stp x6, x7, [x0, #48]
    stp x8, x9, [x0, #64]
    stp x10, x11, [x0, #80]
    stp x12, x13, [x0, #96]
    stp x14, x15, [x0, #112]
    stp x16, x17, [x0, #128]
    stp x18, x19, [x0, #144]
    stp x20, x21, [x0, #160]
    stp x22, x23, [x0, #176]
    stp x24, x25, [x0, #192]
    stp x26, x27, [x0, #208]
    stp x28, x29, [x0, #224]
    mrs x2, sp_el0
    stp x30, x2, [x0, #240]
    mrs x2, elr_el1
    mrs x3, spsr_el1
    stp x2, x3, [x0, #256]
    mrs x2, tpidr_el0
    str x2, [x0, #272]         // reservierte Bytes 280..287 unverändert
    ldp x2, x3, [sp, #128]
    stp x2, x3, [x0]

    // IAR vor dem Abschalten des Timerpegels lesen. Ein synchroner
    // Eintritt darf eine nebenläufig eintreffende IRQ nicht quittieren.
    mrs x14, tpidr_el1
    cbnz x14, .Lack_v3
    cbz x1, .Ldisable
    mov x10, #GICC
    ldr w11, [x10, #0x0c]      // GICC_IAR samt Quell-CPU für EOI behalten
.Ldisable:
    disarm
    mov x12, #GICD
    mov w13, #TIMER_BIT
    str w13, [x12, #0x280]     // veraltetes Pending bei gleichzeitigem SVC löschen
    mov w15, #TIMER_ID
    b .Lack_done
.Lack_v3:
    cbz x1, 1f
    mrs x11, icc_iar1_el1
1:  mov x9, #2
    msr cntv_ctl_el0, x9
    isb
    mov w13, #VTIMER_BIT
    str w13, [x14, #0x280]
    mov w15, #VTIMER_ID
.Lack_done:
    dsb sy
    mov x0, x1
    cbz x1, .Lreturn
    and w12, w11, #0x3ff
    cmp w12, w15
    cinc x0, x0, ne            // 1 für den Timer, 2 für jede andere IRQ
    cmp w12, #1020
    b.lo .Leoi
    mov x0, #3                // spurious IRQ: kein EOI, kein Prozessfehler
    b .Lreturn
.Leoi:
    cbnz x14, 1f
    str w11, [x10, #0x10]      // GICC_EOIR
    b 2f
1:  msr icc_eoir1_el1, x11
    isb
2:  dsb sy
.Lreturn:
    ldr x9, [sp, #104]
    msr tpidr_el0, x9
    ldp x10, x11, [sp, #112]
    msr tpidrro_el0, x10
    msr sp_el0, x11
    ldp x29, x30, [sp, #80]
    ldp x27, x28, [sp, #64]
    ldp x25, x26, [sp, #48]
    ldp x23, x24, [sp, #32]
    ldp x21, x22, [sp, #16]
    ldp x19, x20, [sp], #144
    ret

// Der Kernel und die übrigen Gäste nutzen die Softfloat-Aufrufkonvention.
// Nur der Modell-Thread erhält Zugriff auf die AArch64-FP/SIMD-Einheit.
// Alle 32 Register und beide Statusregister vor und nach jedem Lauf leeren,
// auch beim Abbruch durch eine Zeitgrenze oder einen Speicherfehler.
.Lclear_vector_state:
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        movi v\n\().16b, #0
    .endr
    msr fpcr, xzr
    msr fpsr, xzr
    ret

.global run_model
.type run_model, %function
run_model:
    mrs x9, cpacr_el1
    stp x9, x30, [sp, #-16]!
    bl .Lclear_vector_state
    orr x9, x9, #(3 << 20)
    msr cpacr_el1, x9
    isb
    bl run_user
    bl .Lclear_vector_state
    ldp x9, x30, [sp], #16
    msr cpacr_el1, x9
    isb
    ret
.size run_model, .-run_model

// Vom Test nach dem Modelllauf und nach künstlichen Fehlern aufgerufen.
.global model_registers_clean
.type model_registers_clean, %function
model_registers_clean:
    mrs x0, cpacr_el1
    ubfx x0, x0, #20, #2
    sub x0, x0, #1
    mrs x1, fpcr
    orr x0, x0, x1
    mrs x1, fpsr
    orr x0, x0, x1
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        umov x1, v\n\().d[0]
        orr x0, x0, x1
        umov x1, v\n\().d[1]
        orr x0, x0, x1
    .endr
    cmp x0, #0
    cset x0, eq
    ret
.size model_registers_clean, .-model_registers_clean

// Eigene EL0-Prüfseite. Keine Zuordnung in den produktiven Prozessen.
// x0 = Prüfnummer, x1 = Zieladresse.
.section .probe,"a"
    cmp x0, #1
    b.eq .Lread
    cmp x0, #2
    b.eq .Lwrite
    cmp x0, #3
    b.eq .Lexec
    cmp x0, #4
    b.eq .Lfloat
    cmp x0, #5
    b.eq .Lcall
    cmp x0, #6
    b.eq .Lspin
    ldr x0, [x1]
    add x0, x0, #1
    str x0, [x1]
    b .Ldone
.Lread:
    ldr x0, [x1]
    b .Ldone
.Lwrite:
    str x0, [x1]
    b .Ldone
.Lexec:
    br x1
.Lfloat:
    mrs x0, fpcr
    mrs x2, fpsr
    orr x0, x0, x2
    umov x2, v31.d[1]
    orr x0, x0, x2
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
        movi v\n\().16b, #255
    .endr
    mov x2, #0x400000
    msr fpcr, x2
    mov x2, #1
    msr fpsr, x2
    b .Ldone
.Lcall:
    mov x8, #1
    svc #0
    brk #0
.Lspin:
    b .Lspin
.Ldone:
    mov x8, #0
    svc #0
    brk #0

.bss
.balign 8
.global __program_asids
__program_asids: .skip 8
