ENTRY(_start)
SECTIONS {
    . = 0;
    .text : { KEEP(*(.text._start)) *(.text .text.*) }
    .unexpected : { *(.data* .bss* .got* .plt* .rodata* COMMON) }
    ASSERT(_start == 0 && SIZEOF(.text) <= 0x4000, "init must start at zero and fit one page")
    ASSERT(SIZEOF(.unexpected) == 0, "init is register-only")
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
