SECTIONS {
    .data.image_reset : {
        image_reset_data_start = .;
        *(.data .data.*)
        image_reset_data_end = .;
    }
    .bss.image_reset (NOLOAD) : {
        image_reset_bss_start = .;
        *(.bss .bss.* COMMON)
        image_reset_bss_end = .;
    }
    .image_init_array : {
        image_init_start = .;
        KEEP(*(SORT_BY_INIT_PRIORITY(.init_array.*)))
        KEEP(*(.init_array))
        image_init_end = .;
    }
    .image_control : { *(.image_control) }
}
