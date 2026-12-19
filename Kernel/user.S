// LumaOS EL0. Alle Sprünge und Funktionsadressen sind PC-relativ.
.section .user.text,"ax",%progbits
.balign 4
.global user_entry
.type user_entry, %function

.macro call_os nr
    mov x8, #\nr
    svc #0
.endm

// Bei Verletzung der API meldet x27 die Nummer des laufenden Tests.
.macro expect_zero
    cbnz x0, .Lfail
.endm
.macro expect_one
    cmp x0, #1
    b.ne .Lfail
.endm

user_entry:
    cmp x0, #40
    b.hs .Lintent
    cmp x0,#30
    b.hs .Lweights
    cmp x0, #20
    b.hs .Lipc
    cmp x0, #1
    b.ls .Lparent
    add x27, x0, #0x40
    movz x2, #0x8000, lsl #16
    add x3, x2, #1, lsl #12
    movz x4, #0x8001, lsl #16
    cmp x0, #2
    b.eq .Lkernel_read
    cmp x0, #3
    b.eq .Lcode_write
    cmp x0, #4
    b.eq .Ldata_exec
    cmp x0, #5
    b.eq .Lheap_read
    cmp x0, #6
    b.eq .Lguard_write
    cmp x0, #7
    b.eq .Lfreed_read
    cmp x0, #8
    b.eq .Luart_read
    cmp x0, #11
    b.eq .Llive
    cmp x0, #12
    b.eq .Lsvc_loop
    cmp x0, #13
    b.eq .Lgroup_fault
    cmp x0, #10
    b.eq .Lpeer
    cmp x0, #9
    b.ne .Lfail
.Lbudget:
    b .Lbudget

// Jede Fortsetzung nach einem erwarteten Abbruch meldet 0x40 + Modus.
.Lpeer:
    ldr x5, [x1]                  // EL1-Alias der privaten Seite von Prozess 1
    b .Lfail
.Lkernel_read:
    movz x2, #0x4008, lsl #16
    ldr w5, [x2]                  // FAR 0x40080000
    b .Lfail
.Lcode_write:
    str wzr, [x2]                 // FAR 0x80000000
    b .Lfail
.Ldata_exec:
    movz w5, #0x03c0
    movk w5, #0xd65f, lsl #16     // RET, falls die Datenseite ausführbar wäre
    str w5, [x3]
    dsb ish
    isb
    blr x3                        // FAR 0x80001000
    b .Lfail
.Lguard_write:
    sub x2, sp, #1, lsl #12
    sturb wzr, [x2, #-1]          // FAR 0x801fefff
    b .Lfail
.Lfreed_read:
    call_os 2
    cmp x0, x4
    b.ne .Lfail
    str x27, [x4]
    call_os 3
    expect_one
.Lheap_read:
    ldr x5, [x4]                  // FAR 0x80010000
    b .Lfail
.Luart_read:
    movz x2, #0x0900, lsl #16
    ldr w5, [x2]                  // FAR 0x09000000
    b .Lfail

// Privatseite: +0 Prozessmarker, +8 Handshake, +16 SP des Hauptthreads.
// x19 Marker, x20 Seite, x21 TLS, x22 Handshake, x23 Heap-Anfang.
.macro init_thread tag
    movz x20, #0x8000, lsl #16
    add x20, x20, #1, lsl #12
    add x21, x19, #\tag
    msr tpidr_el0, x21
    add x22, x20, #8
    movz x23, #0x8001, lsl #16
    sub sp, sp, #32
    stp x19, x21, [sp]
    mov x9, sp
    stp x9, x22, [sp, #16]
.endm

.macro check_thread
    ldp x9, x10, [sp]
    cmp x9, x19
    b.ne .Lfail
    cmp x10, x21
    b.ne .Lfail
    ldp x9, x10, [sp, #16]
    cmp sp, x9
    b.ne .Lfail
    cmp x10, x22
    b.ne .Lfail
    mrs x9, tpidr_el0
    cmp x9, x21
    b.ne .Lfail
    ldr x9, [x20]
    cmp x9, x19
    b.ne .Lfail
    ldr x9, [x23]
    cmp x9, x19
    b.ne .Lfail
.endm

// Während des Wartens gibt es weder SVC noch WFE. Auf einer CPU muss der
// Timer umschalten. NZCV bleibt in der Schleife absichtlich unverändert.
.macro send_step step
    mov x9, #\step
    stlr x9, [x22]
.endm
.macro wait_step step, badcond
    mov x10, #\step
1:
    ldar x9, [x22]
    eor x9, x9, x10
    cbnz x9, 1b
    b.\badcond .Lfail
.endm

.Lparent:
    movz x19, #0x51a7
    movk x19, #0x4275, lsl #48
    add x19, x19, x0
    init_thread 0x100
    mov x27, #0x10
    ldp x9, x10, [x20]
    orr x9, x9, x10
    cbnz x9, .Lfail
    str x19, [x20]
    mov x9, sp
    str x9, [x20, #16]

    mov x27, #0x11
    mov x0, x20                   // Start in einer Datenseite verweigern
    mov x1, #0
    call_os 1
    expect_zero
    mov x0, x19
    call_os 255
    expect_zero
    mov x0, x20                   // Die statische Datenseite bleibt gemappt
    call_os 3
    expect_zero
    mov x0, x23                   // Noch nicht reserviert
    call_os 3
    expect_zero
    mov x0, #1                    // Kein Warten auf sich selbst
    call_os 5
    expect_zero
    mov x0, #2                    // Kein Warten auf einen freien Threadplatz
    call_os 5
    expect_zero
    mov x0, #-1                   // Keine Thread-ID außerhalb der Tabelle
    call_os 5
    expect_zero

    // Alle 16 Seiten reservieren. Je Seite alle 512 Wörter kontrollieren
    // und einen seitenspezifischen Wert eintragen.
    mov x27, #0x12
    mov x24, #0
.Lallocate:
    call_os 2
    add x25, x23, x24, lsl #12
    cmp x0, x25
    b.ne .Lfail
    add x26, x19, x24
    mov x9, #512
.Lfill:
    ldr x10, [x25]
    cbnz x10, .Lfail
    str x26, [x25], #8
    subs x9, x9, #1
    b.ne .Lfill
    add x24, x24, #1
    cmp x24, #16
    b.ne .Lallocate
    mov x27, #0x13
    call_os 2
    expect_zero
    add x0, x23, #1
    call_os 3
    expect_zero
    add x0, x23, #16, lsl #12
    call_os 3
    expect_zero

    mov x27, #0x14
    add x24, x23, #3, lsl #12
    mov x0, x24
    call_os 3
    expect_one
    mov x0, x24
    call_os 3
    expect_zero
    call_os 2
    cmp x0, x24
    b.ne .Lfail
    mov x9, #512
    add x26, x19, #3
.Lscrub:
    ldr x10, [x24]
    cbnz x10, .Lfail
    str x26, [x24], #8
    subs x9, x9, #1
    b.ne .Lscrub

    // Register mit unterschiedlichen Sollwerten über yield hinweg prüfen.
    mov x27, #0x20
    .irp r,1,2,3,4,5,6,7,9,10,11,12,13,14,15,16,17,18,24,25,26,28,29,30
        add x\r, x21, #\r
    .endr
    cmp xzr, x21
    call_os 4
    b.pl .Lfail
    expect_one
    cmp x8, #4
    b.ne .Lfail
    .irp r,1,2,3,4,5,6,7,9,10,11,12,13,14,15,16,17,18,24,25,26,28,29,30
        sub x0, x\r, x21
        cmp x0, #\r
        b.ne .Lfail
    .endr
    check_thread

    mov x27, #0x30
    adr x0, .Lworker
    mov x1, x19
    call_os 1
    cmp x0, #0
    b.le .Lfail
    mov x27, #0x31
    cmp x19, x19
    send_step 1
    wait_step 2, ne
    check_thread
    cmp x19, x19
    send_step 3
    wait_step 4, ne
    check_thread
    // Worker hat seine letzten Zugriffe auf den Heap abgeschlossen.
    mov x27, #0x32
    mov x24, #0
.Lrelease:
    add x0, x23, x24, lsl #12
    add x26, x19, x24
    ldr x9, [x0]
    ldr x10, [x0, #4088]
    cmp x9, x26
    b.ne .Lfail
    cmp x10, x26
    b.ne .Lfail
    call_os 3
    expect_one
    add x24, x24, #1
    cmp x24, #16
    b.ne .Lrelease
    mov x0, #2
    b .Lwait_peer

.Lworker:
    mov x19, x0
    init_thread 0x200
    mov x27, #0x33
    cmp x19, #0
    wait_step 1, eq
    check_thread
    ldr x9, [x20, #16]
    cmp sp, x9
    b.eq .Lfail
    cmp x19, #0
    send_step 2
    wait_step 3, eq
    check_thread
    send_step 4
    mov x0, #1
    // Beide warten aufeinander. Der erste Aufrufer blockiert, beim zweiten
    // erkennt der Kernel den Zyklus. Dessen Exit weckt den ersten wieder auf.
.Lwait_peer:
    call_os 5
    cmp x0, #1
    b.hi .Lfail
.Lsuccess:
    mov x0, #0
    call_os 0
    mov x27, #0x3f
.Lfail:
    mov x0, x27
    call_os 0
    b .Lfail


// Interaktiv. Der Hauptthread und drei Worker zählen in vier privaten Slots
// desselben Prozesses. Die einzige Kommunikation mit EL1 sind die Start-SVCs.
// Jeder Zähler hat genau einen Schreiber. Die Schleifen geben die CPU nie ab.
.Llive:
    mov x19, #1
1:  adr x0, .Lcount
    mov x1, x19
    call_os 1
    cbz x0, .Lfail
    add x19, x19, #1
    cmp x19, #4
    b.lo 1b
    // Ein fünfter Thread muss am gemeinsamen Prozesslimit scheitern.
    adr x0, .Lcount
    mov x1, #4
    call_os 1
    expect_zero
    mov x0, #0
.Lcount:
    movz x2, #0x8000, lsl #16
    add x2, x2, #1, lsl #12
    add x3, x2, x0, lsl #3
    mov x4, #0
    movz x5, #0x4008, lsl #16
2:  add x4, x4, #1
    str x4, [x3]
    ldr x7, [x2,#64]
    cbz x7, 2b
    // Vom Monitor angeforderter, reproduzierbarer Schutzfehler.
    ldr x8, [x5]
    b .Lfail

// Laufende Systemaufrufe dürfen kein neues Zeitbudget erzeugen.
.Lsvc_loop:
    call_os 255
    b .Lsvc_loop

// Auch der Geschwisterthread und noch belegte Heap-Frames müssen bei einem
// Fehler des Hauptthreads verschwinden.
.Lgroup_fault:
    call_os 2
    cbz x0, .Lfail
    adr x0, .Lbudget
    mov x1, #0
    call_os 1
    cbz x0, .Lfail
    b .Lkernel_read
.include "../weights.inc"
.include "../ipc.inc"
.include "../intent.inc"
.size user_entry, .-user_entry
.include "../intent_weights.inc"
