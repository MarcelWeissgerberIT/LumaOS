// Vom ELF-Lader genullter, nicht ausführbarer Arbeitsspeicher.
// [0,4096) Eingabe und TTY, danach eine Projektdatei plus Prüfpuffer.
.bss
.balign 4096
workspace:
    .skip 73728

.text
.global _start
_start:
    adrp x0, workspace
    add x0, x0, :lo12:workspace
    bl shell
    mov x8, #94
    svc #0
    brk #0
