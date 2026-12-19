// Linux AArch64. Zwei echte Threads mit gemeinsamem Adressraum.
// Fehlercode in x25 benennt die zuletzt begonnene Prüfung.
.macro call nr
    mov x8, #\nr
    svc #0
.endm
.section .rodata,"a"
message:
    .ascii "THREADS PASS\n"
.set message_len, .-message
.text
.global _start
_start:
    adrp x19, shared
    add x19, x19, :lo12:shared
    add x23, x19, #96
    msr tpidr_el0, x23
    call 178
    mov x20, x0

    // Socketpaar. Ein leerer nicht blockierender Endpunkt liefert EAGAIN.
    mov x25, #11
    mov x0, #1
    mov x1, #0x801
    mov x2, #0
    mov x3, x19
    call 199
    cbnz x0, failed
    ldr w0, [x19, #4]
    add x1, x19, #64
    mov x2, #8
    call 63
    cmn x0, #11
    b.ne failed

    // Ereigniszähler für die Antwort des Kindes bei epoll anmelden.
    mov x25, #12
    mov x0, #0
    mov x1, #0x800
    call 19
    tbnz x0, #63, failed
    mov x22, x0
    mov x0, #0
    call 20
    tbnz x0, #63, failed
    mov x21, x0
    mov x1, #1
    mov x2, x22
    add x3, x19, #32
    mov x4, #0xbeef
    stp x1, x4, [x3]
    call 21
    cbnz x0, failed

    // parent_tid bei +8, clear_child_tid bei +12, Futex bei +16.
    mov x25, #13
    mov w9, #1
    str w9, [x19, #12]
    mov x0, #0x0f00
    movk x0, #0x7d, lsl #16
    add x1, x19, #8192
    add x2, x19, #8
    add x3, x19, #128
    add x4, x19, #12
    call 220
    cbz x0, child
    tbnz x0, #63, failed
    ldr w9, [x19, #8]
    cmp x0, x9
    b.ne failed
    cmp x0, x20
    b.eq failed
    mrs x9, tpidr_el0
    cmp x9, x23
    b.ne failed

    // Dem Kind ein Wort senden und genau einen wartenden Thread wecken.
    mov x25, #14
    mov x9, #0xcafe
    str x9, [x19, #56]
    ldr w0, [x19]
    add x1, x19, #56
    mov x2, #8
    call 64
    cmp x0, #8
    b.ne failed
    mov x24, #128
wake:
    add x0, x19, #16
    mov x1, #129
    mov x2, #1
    call 98
    cmp x0, #1
    b.eq awakened
    cbnz x0, failed
    // Ein präemptives Linux kann den Elternthread zuerst ausführen.
    call 124
    subs x24, x24, #1
    b.ne wake
    b failed
awakened:
    mov x25, #15
    mov x0, x21
    add x1, x19, #32
    stp xzr, xzr, [x1]
    mov x2, #1
    mov x3, #-1
    mov x4, #0
    mov x5, #8
    call 22
    cmp x0, #1
    b.ne failed
    ldr w9, [x19, #32]
    cmp w9, #1
    b.ne failed
    ldr x9, [x19, #40]
    mov x10, #0xbeef
    cmp x9, x10
    b.ne failed
    mov x0, x22
    add x1, x19, #72
    mov x2, #8
    call 63
    cmp x0, #8
    b.ne failed
    ldr x9, [x19, #72]
    cmp x9, #7
    b.ne failed

    // Das Ende des Kindes löscht clear_child_tid. Der Elternthread behält TLS.
    mov x25, #16
    add x0, x19, #12
    mov x1, #0
    mov x2, #1
    mov x3, #0
    call 98
    cbz x0, joined
    cmn x0, #11
    b.ne failed
joined:
    ldr w9, [x19, #12]
    cbnz w9, failed
    mrs x9, tpidr_el0
    cmp x9, x23
    b.ne failed
    mov x0, #1
    adr x1, message
    mov x2, #message_len
    call 64
    cmp x0, x2
    b.ne failed
    mov x25, #0
failed:
    mov x0, x25
    call 94
    brk #0

child:
    mov x25, #21
    add x9, x19, #8192
    cmp sp, x9
    b.ne failed
    add x24, x19, #128
    mrs x9, tpidr_el0
    cmp x9, x24
    b.ne failed
    call 178
    ldr w9, [x19, #8]
    cmp x0, x9
    b.ne failed
    mov x25, #22
    add x0, x19, #16
    mov x1, #128
    mov x2, #0
    mov x3, #0
    call 98
    cbnz x0, failed
    mrs x9, tpidr_el0
    cmp x9, x24
    b.ne failed
    mov x25, #23
    ldr w0, [x19, #4]
    add x1, x19, #64
    mov x2, #8
    call 63
    cmp x0, #8
    b.ne failed
    ldr x9, [x19, #64]
    mov x10, #0xcafe
    cmp x9, x10
    b.ne failed
    mov x9, #7
    str x9, [x19, #80]
    mov x0, x22
    add x1, x19, #80
    mov x2, #8
    call 64
    cmp x0, #8
    b.ne failed
    mov x0, #0
    call 93
    brk #0

.bss
.balign 16
shared:
    .skip 8192
.section .note.GNU-stack,"",%progbits
