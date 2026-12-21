// Vom ELF-Lader genullter, nicht ausführbarer Arbeitsspeicher.
// Aufteilung für den Einzelbefehl in run.rs. Die TTY nutzt nur 72 KiB.
.bss
.balign 4096
workspace:
    .skip 430080

.text
.global _start
_start:
    adrp x0, workspace
    add x0, x0, :lo12:workspace
    ldr x1, [sp]          // argc
    ldr x2, [sp,#16]      // argv[1], bei argc=1 NULL
    add x3, sp, #16
    add x3, x3, x1, lsl #3 // envp starts after the null argv terminator
    bl shell
    mov x8, #94
    svc #0
    brk #0

// Locale of this process, initialized from the Linux environment.
.bss
.global __luma_language
.hidden __luma_language
__luma_language:
    .skip 1
