/* QEMU virt flash only. Never linked into the Apple Mach-O. */
ENTRY(reset)
SECTIONS {
    . = 0;
    .text : { KEEP(*(.reset)) *(.text .text.*) *(.rodata .rodata.*) }
    .unexpected : { *(.data* .bss* .got* .plt* COMMON) }
    ASSERT(reset == 0 && SIZEOF(.text) <= 0x4000, "test ROM exceeds its first page")
    ASSERT(SIZEOF(.unexpected) == 0, "test ROM must be read only")
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
