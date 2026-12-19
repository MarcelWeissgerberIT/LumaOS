// Kleine Linux-ABI-Prüfung für test_apps.py. Keine Einbindung in den Kernel.
.text
.global _start
_start:
    ldr x9, [sp]
    cmp x9, #2
    b.ne failed
    ldr x10, [sp, #16]
    ldrb w9, [x10]
    cmp w9, #'t'
    b.eq timeout
    cmp w9, #'f'
    b.eq fault
    cmp w9, #'s'
    b.eq quota
    cmp w9, #'n'
    b.eq nonzero
    // argv[argc], leeres envp, AT_PHDR und AT_PAGESZ
    ldr x9, [sp, #24]
    ldr x10, [sp, #32]
    orr x9, x9, x10
    cbnz x9, failed
    ldr x10, [sp, #48]
    ldr w9, [x10]
    cmp w9, #6
    b.ne failed
    ldr x10, [sp, #96]
    cmp x10, #4096
    b.ne failed
    // Unbekannter Aufruf, EOF und nicht geöffneter Kanal.
    mov x8, #999
    svc #0
    cmn x0, #38
    b.ne failed
    mov x0, #0
    mov x8, #63
    svc #0
    cbnz x0, failed
    mov x8, #64
    mov x0, #3
    svc #0
    cmn x0, #9
    b.ne failed
    // Ungültiger Zeiger und begrenzte Gesamtausgabe.
    mov x0, #1
    mov x1, #0
    mov x2, #1
    svc #0
    cmn x0, #14
    b.ne failed
    mov x0, #1
    mov x1, sp
    mov x2, #16385
    svc #0
    cmn x0, #27
    b.ne failed
    // 2 iovecs, der erste überspannt zwei Seiten. Zunächst ist der
    // letzte Zeiger ungültig. Es darf keine Teilausgabe übrig bleiben.
    sub sp, sp, #48
    adrp x11, message
    add x11, x11, :lo12:message
    mov x12, #4
    stp x11, x12, [sp]
    mov x12, #3
    stp xzr, x12, [sp, #16]
    mov x0, #1
    mov x1, sp
    mov x2, #2
    mov x8, #66
    svc #0
    cmn x0, #14
    b.ne failed
    umov w13, v31.b[0]
    cbnz w13, failed
    movi v31.16b, #21
    add x11, x11, #4
    str x11, [sp, #16]
    mov x0, #1
    svc #0
    cmp x0, #7
    b.ne failed
    umov w13, v31.b[0]
    cmp w13, #21
    b.ne failed
    mov x0, #42
    mov x8, #94
    svc #0
failed:
    mov x0, #99
    mov x8, #93
    svc #0
timeout:
    b timeout
fault:
    movi v31.16b, #127
    brk #0
quota:
    mov x8, #999
1:  svc #0
    b 1b
nonzero:
    svc #1
.section .rodata
.balign 4096
.space 4094
message:
    .ascii "ABCD\x1b!\n"
