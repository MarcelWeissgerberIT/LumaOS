OUTPUT_ARCH(aarch64)
ENTRY(_enter)
SECTIONS {
    . = 0x80000000;
    .text : { KEEP(*(.text.start)) *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .writable : { *(.bss .bss.* COMMON .data .data.* .got .got.* .tdata .tbss) }
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
ASSERT(_enter == 0x80000000, "wrong EL0 entry point")
ASSERT(. <= 0x80080000, "EL0 code exceeds 512 KiB")
ASSERT(SIZEOF(.writable) == 0, "EL0 writable storage must use the private data pages")
