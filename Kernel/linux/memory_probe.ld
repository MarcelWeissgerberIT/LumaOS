/* Die drei virtuellen Bereiche liegen über den physischen Geräteadressen
   von QEMU virt. Im Adressraum der App müssen sie private Seiten sein. */
OUTPUT_ARCH(aarch64)
ENTRY(_start)
PHDRS {
    code PT_LOAD FLAGS(5);
    constants PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
    protected PT_GNU_RELRO FLAGS(4);
}
SECTIONS {
    . = 0x08000000;
    .text : { *(.text*) } :code
    . = 0x09000000;
    .rodata : { *(.rodata*) } :constants
    . = 0x0a000000;
    .data.rel.ro : { *(.data.rel.ro) . = ALIGN(4096); } :data :protected
    .data : { *(.data) } :data
    .bss : { *(.bss*) } :data
    /DISCARD/ : { *(.comment .note* .eh_frame*) }
}
