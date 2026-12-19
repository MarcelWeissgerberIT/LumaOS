// LumaOS auf QEMU virt, EL1 ohne EL2, MMU aus. CPU 0 weckt CPUs 1..3 per PSCI.
.section .text.boot,"ax"
.global _start
_start:
    msr daifset, #15
    mrs x0, CurrentEL
    cmp x0, #4
    b.ne wrong_el
    msr spsel, #1
    // Vor der ersten Stacknutzung auch die SMP-Seite initialisieren.
    ldr x0, =__bss_start
    ldr x1, =__smp_end
1:  cmp x0, x1
    b.hs 2f
    stp xzr, xzr, [x0], #16
    b 1b
2:  ldr x0, =__stack_top
    mov sp, x0
    bl vectors_init
    bl kernel_main
    b park
wrong_el:
    adr x0, el_error
    bl uart_puts
.global park
park:
    wfe
    b park
el_error:
    .asciz "BOOT ERROR expected EL1\r\n"
.balign 4

// CPU_ON mit dem 64-Bit-PSCI-Aufruf. Bei -smp 4 gilt MPIDR.Aff0 = CPU-ID.
// Die Startadresse ist durch die EL1-Identitätsabbildung auch physisch gültig.
.global start_cpu
.type start_cpu, %function
start_cpu:
    sub x2, x0, #1
    cmp x2, #2
    b.hi .Lbad_cpu
    mov x3, x1                 // context_id wird auf der Ziel-CPU zu x0
    adr x2, secondary_entry
    mov x1, x0
    mov w0, #3
    movk w0, #0xc400, lsl #16
    dsb sy
    hvc #0
    sxtw x0, w0
    ret
.Lbad_cpu:
    mov x0, #-2                // PSCI_INVALID_PARAMETERS
    ret
.size start_cpu, .-start_cpu

.global secondary_entry
.type secondary_entry, %function
secondary_entry:
    msr daifset, #15
    mrs x1, CurrentEL
    cmp x1, #4
    b.ne wrong_el
    msr spsel, #1
    mov x20, x0
    mrs x19, mpidr_el1
    and x19, x19, #0xff
    sub x1, x19, #1
    cmp x1, #2
    b.hi park
    ldr x1, =__stack_top
    add x1, x1, x19, lsl #16
    add x1, x1, x19, lsl #12   // je CPU 64 KiB Stack und 4 KiB Schutzseite
    mov sp, x1
    bl vectors_init
    mov x0, x19
    mov x1, x20
    bl secondary_main
    b park
.size secondary_entry, .-secondary_entry

// Vor der MMU physische Adresse, danach immer der privilegierte Alias.
.macro uart_addr
    mrs x1, sctlr_el1
    tbnz x1, #0, 8f
    mov x1, #0x09000000
    b 9f
8:  mov x1, #0x4fc00000
9:
.endm
.global uart_puts
uart_puts:
    uart_addr
1:  ldrb w2, [x0], #1
    cbz w2, 3f
2:  ldr w3, [x1, #24]
    tbnz w3, #5, 2b
    str w2, [x1]
    b 1b
3:  ret
.global uart_get
uart_get:
    uart_addr
1:  ldr w2, [x1, #24]
    tbnz w2, #4, 1b
    ldr w0, [x1]
    and w0, w0, #255
    ret

.global uart_byte
uart_byte:
    uart_addr
1:  ldr w2, [x1,#24]
    tbnz w2,#5,1b
    str w0,[x1]
    ret

.global fill_frame
fill_frame:
    mov w2, #256
1:  stp x1, x1, [x0], #16
    subs w2, w2, #1
    b.ne 1b
    ret
.global check_zero
check_zero:
    mov w2, #256
    mov x3, xzr
1:  ldp x4, x5, [x0], #16
    orr x3, x3, x4
    orr x3, x3, x5
    subs w2, w2, #1
    b.ne 1b
    cmp x3, #0
    cset w0, eq
    ret

// Nicht blockierender Zugriff für den laufenden Scheduler. 256 = keine Eingabe.
.global uart_try
uart_try:
    uart_addr
    ldr w2, [x1, #24]
    tbnz w2, #4, 1f
    ldr w0, [x1]
    and w0, w0, #255
    ret
1:  mov w0, #256
    ret
