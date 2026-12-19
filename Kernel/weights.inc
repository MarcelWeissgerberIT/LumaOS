// EL0. Beide Leser vergleichen jedes 64-Bit-Wort der drei Blöcke.
// Der Wert eines Testwortes ist seine virtuelle Adresse plus das Muster.
.macro weights_check
    mov x10, #0x40000
1:  ldr x12, [x9]
    add x13, x9, x11
    cmp x12, x13
    b.ne .Lfail
    add x9, x9, #8
    subs x10, x10, #1
    b.ne 1b
.endm

.Lweights:
    add x27, x0, #0x60
    cmp x0, #31
    b.eq .Lweights_write
    cmp x0, #32
    b.eq .Lweights_execute
    cmp x0, #33
    b.eq .Lweights_read
    cmp x0, #30
    b.ne .Lfail

    mov x11, #0x3c003c003c003c00
    movz x9, #0x10, lsl #32
    weights_check
    mov x9, x1                    // 4 GiB + 2 MiB ab Fensterbeginn
    weights_check
    movz x9, #0x12, lsl #32
    sub x9, x9, #512, lsl #12
    weights_check
    call_os 4                     // EL1 entzieht nur A den mittleren Block
    ldr x12, [x1]                 // A muss hier abbrechen
    add x13, x1, x11
    cmp x12, x13
    b.ne .Lfail
    call_os 4                     // auch B gibt ihn ab, EL1 entfernt ihn
    movz x9, #0x10, lsl #32
    weights_check
    movz x9, #0x12, lsl #32
    sub x9, x9, #512, lsl #12
    weights_check
    b .Lsuccess

.Lweights_write:
    ldr x9, [x1]
    str xzr, [x1]
    b .Lfail
.Lweights_execute:
    ldr x9, [x1]
    blr x1
    b .Lfail
.Lweights_read:
    ldr x9, [x1]
    b .Lfail

// Ein exklusiver Besitzer des Pools. Dieses Wort liegt im privilegierten
// BSS und wird beim Booten gemeinsam mit dem übrigen BSS genullt.
.pushsection .bss.weights,"aw",%nobits
.balign 8
.global __model_claimed
__model_claimed:
    .zero 8
.popsection
