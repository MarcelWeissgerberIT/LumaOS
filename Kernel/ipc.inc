// Zwei getrennte EL0-Prozesse auf verschiedenen CPUs. Ein volles oder
// leeres Postfach führt zum erneuten Versuch. Der Timer bleibt aktiv.
.Lipc:
    mov x27, #0x70
    mov x20, x1
    mov x21, #0
    cmp x0, #20
    b.eq .Lsend
    cmp x0, #21
    b.eq .Lreceive
    cmp x0, #22
    b.ne .Lfail
    mov x0, x20
    call_os 6
    expect_zero
    mov x0, x20
    call_os 7
    expect_zero
    cbnz x1, .Lfail
    b .Lsuccess
.Lsend:
    mov x0, x20
    call_os 7
    expect_zero
1:  mov x0, x20
    mov x1, x21
    call_os 6
    cbz x0, 1b
    add x21, x21, #1
    cmp x21, #1024
    b.lo 1b
    b .Lsuccess
.Lreceive:
    mov x0, x20
    call_os 6
    expect_zero
1:  mov x0, x20
    call_os 7
    cbz x0, 1b
    cmp x1, x21
    b.ne .Lfail
    add x21, x21, #1
    cmp x21, #1024
    b.lo 1b
    b .Lsuccess
