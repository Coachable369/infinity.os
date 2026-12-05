#ifndef INFINITY_BOOT_INFO_H
#define INFINITY_BOOT_INFO_H

#include <stdint.h>

#define INFINITY_BOOT_MAGIC UINT64_C(0x494e46424f4f5430)
#define INFINITY_BOOT_VERSION 12u
#define INFINITY_ARCH_X86_64 2u
#define INFINITY_ARCH_AARCH64 3u
/* network_reserved discriminator: firmware_network is an ECAM function address.
   Older kinds retain their original meanings; the handoff layout is unchanged. */
#define INFINITY_NETWORK_ECAM 4u

typedef struct {
    uint64_t magic;
    uint32_t version;
    uint32_t architecture;
    uint64_t memory_map_address;
    uint64_t memory_map_size;
    uint64_t memory_descriptor_size;
    uint64_t firmware_revision;
    uint64_t boot_flags;
    uint64_t framebuffer_address;
    uint64_t framebuffer_size;
    uint32_t framebuffer_width;
    uint32_t framebuffer_height;
    uint32_t framebuffer_stride;
    uint32_t framebuffer_format;
    uint64_t firmware_input;
    uint64_t firmware_pointer;
    uint64_t firmware_runtime_services;
    uint64_t firmware_network;
    uint32_t network_device_count;
    uint32_t network_link_state;
    uint32_t network_mtu;
    uint32_t network_capabilities;
    uint32_t network_mac_length;
    uint32_t network_reserved;
    uint8_t network_mac[32];
    uint8_t firmware_entropy[32];
    uint32_t firmware_entropy_valid;
    uint32_t boot_reserved; /* Optional HDA MMIO BAR below 4 GiB; zero means absent. */
    uint64_t payload_bridge;
    uint64_t model_address;
    uint64_t model_bytes;
    uint64_t model_work_address;
    uint64_t model_work_bytes;
    uint64_t worker_bridge;
    uint64_t native_pool_address;
    uint64_t native_pool_bytes;
    uint64_t kernel_address;
    uint64_t kernel_bytes;
    uint64_t kernel_text_address;
    uint64_t kernel_text_bytes;
    uint64_t kernel_rodata_address;
    uint64_t kernel_rodata_bytes;
    uint64_t kernel_data_address;
    uint64_t kernel_data_bytes;
    uint64_t kernel_page_table;
    uint64_t kernel_stack_address;
    uint64_t kernel_stack_bytes;
    /* 0 unavailable; 1 xAPIC; 2 GICv2 distributor/CPU; 3 GICv3 redistributor/distributor. */
    uint32_t native_controller_kind;
    uint32_t native_controller_reserved;
    uint64_t native_controller_base;
    uint64_t native_controller_auxiliary;
    uint64_t display_exchange; /* Valid only while ARM retains boot services. */
    /* Optional SDXL resources; independent of text/speech and native process memory. */
    uint64_t image_model_address;
    uint64_t image_model_bytes;
    uint64_t image_work_address;
    uint64_t image_work_bytes;
    uint64_t image_model_status;
} InfinityBootInfo;

_Static_assert(sizeof(InfinityBootInfo) == 440, "BootInfo ABI changed");

#endif
