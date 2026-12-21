ENTRY(_start)
PHDRS { code PT_LOAD FLAGS(5); ro PT_LOAD FLAGS(4); rw PT_LOAD FLAGS(6); }
SECTIONS {
    __image = 0;
    . = 0x4000;
    .text : { KEEP(*(.text.head)) *(.text .text.*)
        . = ALIGN(0x4000);
        __el0 = .;
        KEEP(*(.service))
        __el0_end = .;
        . = ALIGN(0x4000); } :code
    __ro = .;
    .rodata : { *(.rodata .rodata.*) . = ALIGN(0x4000); } :ro
    __data = .;
    .data : {
        __report = .;
        . += 0x4000;
        *(.data .data.* .bss .bss.* COMMON)
        . = ALIGN(0x4000);
        __test_page = .;
        . += 0x4000;
        __tables = .;
        . += 32 * 0x4000;
        __private = .;
        . += (2 + 2 * SYSTEM_IMAGE) * 0x4000;
        __init_exec = .;
        . += SYSTEM_IMAGE * 0x4000;
        __home_exec = .;
        . += SYSTEM_IMAGE * 0x4000;
        __guard = .;
        . += 0x4000;
        __stack_bottom = .;
        . += 0x20000;
        __stack_top = .;
        /* The firmware owns every other byte of physical RAM. */
        __ramdisk = .;
        . += SYSTEM_IMAGE * 0x2000000;
        __data_end = .;
    } :rw
    .bad : { *(.got* .plt*) }
    ASSERT(__el0_end - __el0 <= 0x4000, "EL0 passt nicht auf eine Seite")
    ASSERT(SIZEOF(.bad) == 0, "absolute Adresse oder dynamisches Binden")
    ASSERT(__stack_top < 0x100000, "Startbereich zu gross")
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
