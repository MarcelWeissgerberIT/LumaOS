OUTPUT_ARCH(aarch64)
ENTRY(_start)
PHDRS {
    code PT_LOAD FLAGS(5);
    ro PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
    programs PT_LOAD FLAGS(4);
}
SECTIONS {
    . = 0x40080000;
    .text : { KEEP(*(.text.boot)) *(.text .text.*) } :code
    . = ALIGN(4096);
    __text_end = .;
    /* Keep local branch tables and assembler data close to EL1 code.
       Rust string and bitmap literals live in the RO image below. */
    .rodata : { *(.rodata .rodata._* .rodata..Lswitch* .rodata.cst* .rodata.intent) } :ro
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
        /* CPUs 1..3 each have a guard page before their stack. */
        . += 3 * 0x11000;
        __stacks_end = .;
        __smp_state = .;
        . += 4096;
        __smp_end = .;
    } :data
    /* EL1 maps embedded files read-only and non-executable. EL0 gets
       a separate executable mapping for immutable program code only. */
    .programs 0x48000000 : {
        __apps_start = .;
        KEEP(*(.apps))
        __apps_end = .;
        . = ALIGN(4096);
        __llm_start = .;
        KEEP(*(.llm))
        __llm_end = .;
        . = ALIGN(4096);
        __probe_start = .;
        KEEP(*(.probe))
        __probe_end = .;
        /* The small English model occupies otherwise unused whole pages
           before the block-aligned German model. */
        . = ALIGN(4096);
        __weights_en_start = .;
        KEEP(*(.weights_en))
        __weights_en_end = .;
        . = ALIGN(4096);
        __weights_fly_start = .;
        KEEP(*(.weights_fly))
        __weights_fly_end = .;
        . = ALIGN(4096);
        __weights_script_start = .;
        KEEP(*(.weights_script))
        __weights_script_end = .;
        /* Separate pages, never part of a model or an EL0 mapping. */
        . = ALIGN(4096);
        __kernel_literals_start = .;
        *(.rodata.*)
        __kernel_literals_end = .;
        . = ALIGN(0x200000);
        __weights_start = .;
        KEEP(*(.weights))
        __weights_end = .;
        . = ALIGN(4096);
        __programs_end = .;
    } :programs =0
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
ASSERT(__stacks_end - __stack_guard == 4 * 0x11000, "incorrect stack stride")
ASSERT(__smp_end <= 0x40200000, "kernel exceeds reserved region")
ASSERT(__user_end - __user_start <= 4096, "EL0 code exceeds one page")
ASSERT(user_entry == __user_start, "EL0 entry must begin its own page")

ASSERT(__apps_end > __apps_start && __apps_end - __apps_start <= 0x80000, "invalid app")
ASSERT(__llm_end > __llm_start && __llm_end - __llm_start <= 0x80000, "invalid model program")
ASSERT(__probe_end > __probe_start && __probe_end - __probe_start <= 4096, "invalid probes")
ASSERT(__weights_en_end > __weights_en_start && __weights_en_end <= 0x48200000, "invalid English weights")
ASSERT(__weights_fly_end > __weights_fly_start && __weights_fly_end <= 0x48200000, "invalid fly weights")
ASSERT(__weights_script_end > __weights_script_start && __weights_script_end <= 0x48200000, "invalid script weights")
ASSERT(__weights_start == 0x48200000, "incorrect weights alignment")
ASSERT(__kernel_literals_end <= __weights_start, "kernel literals overlap weights")
ASSERT(__weights_end > __weights_start && __weights_end - __weights_start <= 0x20000000, "invalid weights")
