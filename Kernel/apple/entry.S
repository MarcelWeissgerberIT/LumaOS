// Apple-Übergabe. Alle Verweise sind PC-relativ, keine Fixups zur Laufzeit.
.section .text.head,"ax"
.global _start
resume:
    b stop                 // Kein Resume-Protokoll in diesem frühen Kern.
.balign 64
_start:
    msr daifset, #15
    msr spsel, #1
    mrs x1, CurrentEL
    adr x2, vectors
    cmp x1, #8
    b.eq 1f
    cmp x1, #4
    b.ne stop
    msr vbar_el1, x2
    mrs x3, sctlr_el1
    b 2f
1:  msr vbar_el2, x2
    mrs x3, sctlr_el2
2:  isb
    tbnz x3, #0, stop
    adr x2, __stack_top
    mov sp, x2
    mov x19, x0
    adr x2, __data
    adr x3, __stack_bottom
3:  stp xzr,xzr,[x2],#16
    cmp x2,x3
    b.lo 3b
    lsr x1, x1, #2
    adr x2, __image
    adr x3, __data_end
    adr x4, __report
    bl apple_main
    mov x1, x0
    b finish

.balign 2048
vectors:
.rept 16
    b trapped
    .balign 128
.endr

trapped:
    msr daifset,#15
    mov x1,#0xee
    mrs x2,CurrentEL
    cmp x2,#8
    b.eq 4f
    mrs x2,esr_el1
    mrs x3,elr_el1
    b 5f
4:  mrs x2,esr_el2
    mrs x3,elr_el2
5:  adr x4,__report
    stp x2,x3,[x4,#96]
    b finish

.global fail
fail:
    mov x1,x0
finish:
    adr x4,__report
    str x1,[x4,#8]
    dsb sy
    mov w2, #0x554c
    movk w2, #0x414d,lsl #16
    str x2,[x4]
    dsb sy
stop:
    wfe
    b stop
