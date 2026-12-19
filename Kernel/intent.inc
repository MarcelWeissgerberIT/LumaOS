// Lokaler linearer Klassifikator für vier Anwendungsbereiche. Der EL0-Prozess
// erhält einen privaten Datenrahmen und einen schreibgeschützten Gewichtsblock.
// x0 = 40 für Inferenz, 41 für Schreibschutzprobe. x1 = Modellbasis.
.Lintent:
    mov x27, #0x79
    cmp x0, #41
    b.ne .Lclassify
    str xzr, [x1]                  // erwartet Schreibfehler im 2-MiB-Block
    b .Lfail

.Lclassify:
    movz x2, #0x8000, lsl #16
    add x2, x2, #1, lsl #12        // +0 Ergebnis, +8 Länge, +16 Text
    ldr x3, [x2, #8]
    cbz x3, .Lfail
    cmp x3, #64
    b.hi .Lfail
    add x4, x2, #16
    add x3, x4, x3                 // Ende des Textes
    mov w5, #0                     // letzte zwei Zeichen als 27*a + b
    mov w6, #0                     // letztes Zeichen b
    mov w7, #27
    mov w12, #0                    // Notizen
    mov w13, #0                    // System
    mov w14, #0                    // Hilfe
    mov w15, #0                    // Dateien

.Lnext_byte:
    cmp x4, x3
    b.hs .Lword_end
    ldrb w9, [x4], #1
    orr w9, w9, #32               // ASCII A..Z und a..z auf 1..26
    sub w9, w9, #96
    sub w10, w9, #1
    cmp w10, #25
    b.hi .Lword_end
    cbnz w6, .Lfeature
    b .Lremember
.Lword_end:
    cmp w5, #27                   // keine Trigramme für Einzelbuchstaben
    b.lo .Lreset_word
    mov w9, #0                    // Wortgrenze als letztes Zeichen
.Lfeature:
    madd w10, w5, w7, w9         // 0 <= Index < 27^3
    ldr x10, [x1, x10, lsl #3]
    and w11, w10, #255
    add w12, w12, w11
    ubfx w11, w10, #8, #8
    add w13, w13, w11
    ubfx w11, w10, #16, #8
    add w14, w14, w11
    add w15, w15, w10, lsr #24
    cbz w9, .Lreset_word
.Lremember:
    madd w5, w6, w7, w9
    mov w6, w9
    b .Lnext_byte
.Lreset_word:
    mov w5, #0
    mov w6, #0
    cmp x4, x3
    b.lo .Lnext_byte

    // Ein Gleichstand soll keine App auswählen. Die beiden größten Werte
    // werden daher unabhängig von der Reihenfolge der Klassen verglichen.
    stp w12, w13, [x2, #80]
    stp w14, w15, [x2, #88]
    add x4, x2, #80
    mov w5, #0                     // Klassenindex
    mov w6, #0                     // Höchstwert
    mov w7, #0                     // zweithöchster Wert
    mov w0, #0                     // Standardwert „unbekannt“
.Lrank:
    ldr w9, [x4], #4
    add w5, w5, #1
    cmp w9, w6
    csel w0, w5, w0, hi
    csel w10, w6, w9, hi
    csel w6, w9, w6, hi
    cmp w10, w7
    csel w7, w10, w7, hi
    cmp w5, #4
    b.lo .Lrank
    cmp w6, #32                   // Mindestwert 32
    csel w0, w0, wzr, hs
    cmp w6, w7, lsl #1            // mindestens doppelt so hoch wie Platz 2
    csel w0, w0, wzr, hs
    str x0, [x2]
    b .Lsuccess
