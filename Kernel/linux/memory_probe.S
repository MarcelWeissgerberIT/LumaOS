// Nur in test_memory.py gebaut. Keine Abhängigkeit von einem Linux-Host.
// Jeder Versuch durchläuft die gleichen Prüfungen vor dem gezielten Zugriff.
.text
.global _start
_start:
    ldr x9, [sp]
    cmp x9, #2
    b.ne failed
    ldr x9, [sp, #16]
    ldrb w19, [x9]
    mrs x17, tpidr_el0
    cbnz x17, failed
    umov x17, v31.d[0]
    cbnz x17, failed
    mov x17, #0x7ab
    msr tpidr_el0, x17
    movi v31.16b, #21

    // AT_RANDOM in auxv nach argc, argv und dem letzten envp-Zeiger prüfen.
    // Die 16 Bytes verlassen den privaten Stack dieser Test-App nicht.
    add x13, sp, #32    // argc == 2, zwei argv-Zeiger und das abschließende NULL
1:  ldr x14, [x13], #8
    cbnz x14, 1b
2:  ldp x14, x15, [x13], #16
    cbz x14, failed
    cmp x14, #25
    b.ne 2b
    cbz x15, failed
    ldp x14, x16, [x15]
    orr x14, x14, x16
    cbz x14, failed

    // Anfang des 2-MiB-Stacks, RX über GIC, RO über UART, RELRO über VirtIO.
    mov x20, #0x3fe00000
    str x17, [x20]
    mov x9, #0x09000000
    ldr x10, [x9]
    cmp x10, #811
    b.ne failed
    mov x21, #0x0a000000
    ldr x10, [x21]
    cmp x10, #966
    b.ne failed
    adrp x25, storage
    add x25, x25, :lo12:storage
    ldr x10, [x25]
    cbnz x10, failed
    str x17, [x25]

    // mmap(PROT_NONE), danach mprotect über eine L3-Grenze.
    mov x0, #0
    mov x1, #0x200000
    add x1, x1, #0x4000
    mov x2, #0
    mov x3, #0x22
    mov x4, #-1
    mov x5, #0
    mov x8, #222
    svc #0
    tbnz x0, #63, failed
    mov x22, x0
    add x23, x0, #0x200000
    add x0, x22, #0x2000
    mov x1, #0x200000
    add x1, x1, #0x2000
    mov x2, #3
    mov x8, #226
    svc #0
    cbnz x0, failed
    ldr x11, [x23]
    cbnz x11, failed
    str x17, [x23]

    // W+X, der Übergang RW nach RX und das Aufweichen von RELRO sind verboten.
    mov x0, x23
    mov x1, #4096
    mov x2, #7
    mov x8, #226
    svc #0
    tbz x0, #63, failed
    mov x0, x23
    mov x2, #5
    svc #0
    tbz x0, #63, failed
    mov x0, x21
    mov x2, #3
    svc #0
    tbz x0, #63, failed

    // Nach dem Wechsel von RW zu RO müssen die geschriebenen Daten noch lesbar sein.
    mov x0, x23
    mov x2, #1
    svc #0
    cbnz x0, failed
    ldr x9, [x23]
    cmp x9, x17
    b.ne failed
    mrs x10, tpidr_el0
    cmp x10, x17
    b.ne failed
    umov w10, v31.b[0]
    cmp w10, #21
    b.ne failed

    // Marker verhindert, dass ein früher Fehler als bestandener Test gilt.
    mov x0, #1
    adrp x1, marker
    add x1, x1, :lo12:marker
    mov x2, #6
    mov x8, #64
    svc #0
    cmp x0, #6
    b.ne failed

    cmp x19, #'r'
    b.eq relro_write
    cmp x19, #'s'
    b.eq stack_guard
    cmp x19, #'p'
    b.eq protected_write
    cmp x19, #'n'
    b.eq none_read
    cmp x19, #'g'
    b.eq gic_read
    cmp x19, #'u'
    b.eq uart_read
    cmp x19, #'x'
    b.eq text_write
    cmp x19, #'d'
    b.eq data_exec
    cmp x19, #'t'
    b.eq timeout

    mov x0, x23
    mov x1, #4096
    mov x8, #215
    svc #0
    cbnz x0, failed
    cmp x19, #'m'
    b.eq removed_read
    cmp x19, #'a'
    b.ne failed
    // Dieselbe Adresse muss nach erneuter Belegung wieder Null enthalten.
    mov x0, x23
    mov x2, #3
    mov x3, #0x32
    mov x4, #-1
    mov x5, #0
    mov x8, #222
    svc #0
    cmp x0, x23
    b.ne failed
    ldr x11, [x23]
    cbnz x11, failed
    mov x0, #42
    b done

relro_write:
    str x17, [x21]
    b failed
stack_guard:
    ldur x0, [x20, #-8]
    b failed
protected_write:
    str x17, [x23]
    b failed
none_read:
    ldr x0, [x22]
    b failed
removed_read:
    ldr x0, [x23]
    b failed
gic_read:
    mov x9, #0x4fe00000
    ldr w0, [x9]
    b failed
uart_read:
    mov x9, #0x4fc00000
    ldr w0, [x9, #24]
    b failed
text_write:
    mov x9, #0x08000000
    str x17, [x9]
    b failed
data_exec:
    adrp x9, return_instruction
    add x9, x9, :lo12:return_instruction
    blr x9
    b failed
timeout:
    b timeout
failed:
    mov x0, #99
done:
    mov x8, #93
    svc #0

.section .rodata,"a",@progbits
    .quad 811
marker:
    .ascii "BEREIT"
.section .data.rel.ro,"aw",@progbits
    .quad 966
.data
return_instruction:
    .word 0xd65f03c0   // RET. Eine erlaubte Ausführung würde zum Fehlerpfad führen.
.bss
.balign 8
storage:
    .space 8192
