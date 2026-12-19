OUTPUT_ARCH(aarch64)
ENTRY(_start)
PHDRS {
    code PT_LOAD FLAGS(5);
    ro PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
}
SECTIONS {
    . = 0x40080000;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) } :code
    . = ALIGN(4096);
    __text_end = .;
    .rodata : { *(.rodata .rodata.*) } :ro
    . = ALIGN(4096);
    .user : { __user_start = .; KEEP(*(.user.text)) __user_end = .; . = ALIGN(4096); } :ro =0
    . = ALIGN(4096);
    __ro_end = .;
    .data : { *(.data .data.*) } :data
    .bss (NOLOAD) : ALIGN(16) {
        __bss_start = .;
        *(.bss .bss.* COMMON)
        . = ALIGN(16);
        __bss_end = .;
        . = ALIGN(4096);
        __frame_records = .;
        . += 32256 * 16;
        __stack_guard = .;
        . += 4096;
        __stack_floor = .;
        . += 65536;
        __stack_top = .;
        /* CPUs 1..3 jeweils mit einer Schutzseite vor dem Stack. */
        . += 3 * 0x11000;
        __stacks_end = .;
        __smp_state = .;
        . += 4096;
        __smp_end = .;
    } :data
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
ASSERT(__stacks_end - __stack_guard == 4 * 0x11000, "incorrect stack stride")
ASSERT(__smp_end <= 0x40200000, "kernel exceeds reserved region")
ASSERT(__user_end - __user_start <= 4096, "EL0 code exceeds one page")
ASSERT(user_entry == __user_start, "EL0 entry must begin its own page")
