// Der Linux-Startstack beginnt mit argc, direkt gefolgt von argv.
.text
.global _start
.type _start, %function
_start:
    ldr x0, [sp]
    add x1, sp, #8
    sub sp, sp, #32
    mov x2, sp
    bl summe
    mov x8, #93
    svc #0
    brk #0
.size _start, .-_start

// no_core stellt keine Integer-Division bereit.
.global div10
.type div10, %function
div10:
    mov x1, #10
    udiv x0, x0, x1
    ret
.size div10, .-div10
.section .note.GNU-stack,"",%progbits

// Locale of this process, initialized from the Linux environment.
.bss
.global __luma_language
.hidden __luma_language
__luma_language:
    .skip 1
