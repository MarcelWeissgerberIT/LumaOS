// Ein Argument pro Zeile. Die Zeichen in argv bleiben unverändert.
.text
.global _start
.type _start, %function
_start:
    // Der Loader muss auch den Teil jenseits der ersten Seite mit Nullen
    // füllen. Das letzte Byte dient anschließend als schreibbarer LF-Puffer.
    adrp x21, scratch
    add x21, x21, :lo12:scratch
    mov x10, #4097
.Lcheck:
    ldrb w11, [x21], #1
    cbnz w11, .Lbss_error
    subs x10, x10, #1
    b.ne .Lcheck
    mov w11, #10
    strb w11, [x21, #-1]!

    ldr x19, [sp]
    add x20, sp, #16
    cmp x19, #1
    b.ls .Ldone
    sub x19, x19, #1
.Largument:
    ldr x1, [x20], #8
    mov x2, #0
.Lscan:
    ldrb w10, [x1, x2]
    cbz w10, .Lline
    add x2, x2, #1
    b .Lscan
.Lline:
    mov x0, #1
    bl write_all
    cbnz x0, .Lexit
    mov x0, #1
    mov x1, x21
    mov x2, #1
    bl write_all
    cbnz x0, .Lexit
    subs x19, x19, #1
    b.ne .Largument
.Ldone:
    mov x0, #0
    b .Lexit
.Lbss_error:
    mov x0, #1
.Lexit:
    mov x8, #93
    svc #0
    brk #0
.size _start, .-_start
.bss
.balign 8
scratch:
    .skip 4097
.section .note.GNU-stack,"",%progbits
