#![no_std]
#![no_main]

// Shared no-allocator TCP/HTTP mechanisms for the native service adapter.
pub use infinity_http as http_transport;

mod boot_info;
mod bootstrap;
mod console;
mod crash;
#[path = "../drivers/mod.rs"]
mod drivers;
mod intent;
mod install_boot;
mod memory;
#[cfg(target_arch = "x86")]
#[path = "../arch/x86/output.rs"]
mod output;
#[cfg(target_arch = "x86_64")]
#[path = "../arch/x86_64/output.rs"]
mod output;
#[cfg(target_arch = "aarch64")]
#[path = "../arch/aarch64/output.rs"]
mod output;
#[path = "../runtime/mod.rs"]
mod runtime;
#[path = "../storage/mod.rs"]
mod storage;
mod system;
#[path = "../runtime/system_sounds.rs"]
mod system_sounds;
#[path = "../ui/mod.rs"]
mod ui;

use boot_info::{BootInfo, BOOT_MAGIC, BOOT_VERSION};

// ------------------------=
// FUNC: write_boot_number
// DESC: Emits one allocation-free decimal boot diagnostic to the architecture serial sink.
// ------------------=
unsafe fn write_boot_number(label: &[u8], mut value: u64) {
    output::write(label);
    let mut digits=[0u8;20];let mut length=0;
    loop {digits[19-length]=b'0'+(value%10) as u8;length+=1;value/=10;if value==0{break;}}
    output::write(&digits[20-length..]);output::write(b"\n");
}
use core::{ffi::c_void, panic::PanicInfo};

#[no_mangle]
// ------------------------=
// FUNC: memcpy
// DESC: Implements the memcpy operation.
// ------------------=
pub unsafe extern "C" fn memcpy(
    destination: *mut c_void,
    source: *const c_void,
    count: usize,
) -> *mut c_void {
    memory::copy(destination.cast(), source.cast(), count);
    destination
}

#[no_mangle]
// ------------------------=
// FUNC: memmove
// DESC: Copies overlapping freestanding memory ranges in the safe direction.
// ------------------=
pub unsafe extern "C" fn memmove(
    destination: *mut c_void,
    source: *const c_void,
    count: usize,
) -> *mut c_void {
    memory::move_bytes(destination.cast(), source.cast(), count);
    destination
}

#[no_mangle]
// ------------------------=
// FUNC: memset
// DESC: Implements the memset operation.
// ------------------=
pub unsafe extern "C" fn memset(destination: *mut c_void, value: i32, count: usize) -> *mut c_void {
    memory::fill(destination.cast(), value as u8, count);
    destination
}

#[no_mangle]
// ------------------------=
// FUNC: memcmp
// DESC: Implements the memcmp operation.
// ------------------=
pub unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, count: usize) -> i32 {
    let left = left.cast::<u8>();
    let right = right.cast::<u8>();
    for index in 0..count {
        let a = core::ptr::read(left.add(index));
        let b = core::ptr::read(right.add(index));
        if a != b {
            return a as i32 - b as i32;
        }
    }
    0
}

#[no_mangle]
// ------------------------=
// FUNC: infinity_kernel_entry
// DESC: Implements the infinity kernel entry operation.
// ------------------=
pub extern "C" fn infinity_kernel_entry(info: *const BootInfo) -> ! {
    initialize_kernel(info);
    drivers::input::run()
}

#[inline(never)]
// ------------------------=
// FUNC: initialize_kernel
// DESC: Completes startup in a returning frame so construction temporaries cannot occupy the input loop's stack for the lifetime of the OS.
// ------------------=
fn initialize_kernel(info: *const BootInfo) {
    crash::register_boot_info(info);
    let valid = !info.is_null()
        && unsafe {
            (*info).magic == BOOT_MAGIC
                && (*info).version == BOOT_VERSION
                && (*info).architecture == expected_architecture()
                && (*info).memory_descriptor_size != 0
        };

    if !valid {
        unsafe {
            output::initialize(0);
        }
        crash::fatal(
            crash::CrashReason::InvalidBootInformation,
            b"BOOTINFO CONTRACT VALIDATION FAILED",
        );
    }

    let info = unsafe { &*info };
    storage::payload::initialize(info.payload_bridge);
    unsafe {
        output::initialize(info.boot_flags);
    }
    unsafe {
        output::write(b"InfinityOS\nKernel online.\n");
    }
    crash::set_phase(crash::CrashPhase::Drivers);
    let devices = drivers::initialize(info);
    crash::set_phase(crash::CrashPhase::Runtime);
    if info.native_pool_address != 0 {
        let _ = runtime::native_memory::initialize(info.native_pool_address, info.native_pool_bytes);
    }
    #[cfg(all(feature="native-compiler", any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe {
        use runtime::native_memory::{KernelAccessMap,MappedRange};
        let mapped=|address,bytes|MappedRange{virtual_address:address,physical_address:address,bytes};
        runtime::native_compile_job::initialize(KernelAccessMap {
            text:mapped(info.kernel_text_address,info.kernel_text_bytes),
            rodata:mapped(info.kernel_rodata_address,info.kernel_rodata_bytes),
            data:mapped(info.kernel_data_address,info.kernel_data_bytes),
            stack:mapped(info.kernel_stack_address,info.kernel_stack_bytes),gateway:mapped(0,0),
        },info.native_controller_kind,info.native_controller_reserved,info.native_controller_base,info.native_controller_auxiliary);
        write_boot_number(b"[native] pool bytes=",info.native_pool_bytes);
        write_boot_number(b"[native] controller kind=",info.native_controller_kind as u64);
        write_boot_number(b"[native] controller reason=",info.native_controller_reserved as u64);
    }
    runtime::initialize(cfg!(target_arch = "x86") || info.boot_flags & 32 == 0);
    #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    unsafe { runtime::native_python_entropy::initialize(&info.firmware_entropy, info.firmware_entropy_valid == 1); }
    storage::initialize_installation_identity(
        &info.firmware_entropy,
        info.firmware_entropy_valid == 1,
    );
    let _ =
        runtime::initialize_node_identity(&info.firmware_entropy, info.firmware_entropy_valid == 1);
    let _ = runtime::register_local_compute_resources(info.native_pool_bytes, 1);
    if info.network_device_count > 0 {
        let mut hardware_address = [0u8; 6];
        hardware_address.copy_from_slice(&info.network_mac[..6]);
        let _ = runtime::register_firmware_network_device(
            runtime::network::types::FirmwareNetworkDevice {
                firmware_handle: info.firmware_network,
                device_id: if hardware_address == [0; 6] {
                    0x5545_4649_4e45_5430
                } else {
                    u64::from_le_bytes([
                        hardware_address[0],
                        hardware_address[1],
                        hardware_address[2],
                        hardware_address[3],
                        hardware_address[4],
                        hardware_address[5],
                        0,
                        0,
                    ])
                },
                hardware_address: if info.network_mac_length >= 6 {
                    Some(hardware_address)
                } else {
                    None
                },
                link_state: match info.network_link_state {
                    2 => runtime::network::types::LinkState::Up,
                    1 => runtime::network::types::LinkState::Down,
                    _ => runtime::network::types::LinkState::Unknown,
                },
                maximum_frame_size: info.network_mtu.min(u16::MAX as u32) as u16,
                can_receive: info.network_capabilities & 1 != 0,
                can_transmit: info.network_capabilities & 2 != 0,
            },
        );
    }
    crash::set_phase(crash::CrashPhase::Storage);
    storage::initialize_object_store();
    runtime::storage_initialized();
    drivers::network::initialize(info);
    drivers::audio::initialize(info);
    // Native speech jobs need workers even before an optional LLM is loaded.
    unsafe { runtime::ai::qwen::workers::initialize(info.worker_bridge); }
    // Warm recognition concurrently with the remaining boot path. The fixed
    // native speech arena keeps Whisper and Kokoro resident together, so this
    // one boot-time preparation also covers every later conversational turn.
    let _ = runtime::ai::voice_input::prepare();
    #[cfg(feature="native-browser")]
    runtime::browser::initialize(info);
    let _ = system_sounds::play_boot_once();
    crash::set_phase(crash::CrashPhase::Services);
    runtime::announce_services();
    crash::set_phase(crash::CrashPhase::UserInterface);
    if info.model_address != 0
        && matches!(info.model_bytes, 2_019_373_888 | 9_225_542_816)
        && info.model_work_address != 0
        && info.model_work_bytes >= if info.model_bytes == 9_225_542_816 { 2880 * 1024 * 1024 } else { 1280 * 1024 * 1024 }
    {
        // SAFETY: the boot ABI owns these dedicated non-overlapping allocations;
        // firmware reserves them and they are handed to the AI service once.
        let model = unsafe {
            core::slice::from_raw_parts_mut(info.model_address as *mut u8, info.model_bytes as usize)
        };
        let arena = unsafe {
            core::slice::from_raw_parts_mut(
                info.model_work_address as *mut u8,
                info.model_work_bytes as usize,
            )
        };
        let ready = runtime::ai::with_ai_runtime(|ai| {
            let (hermes, second) = model.split_at_mut(2_019_373_888);
            let first_arena_bytes = if second.is_empty() { arena.len() } else { 1600 * 1024 * 1024 };
            let (hermes_arena, second_arena) = arena.split_at_mut(first_arena_bytes);
            let ready = ai.load_hermes(hermes, hermes_arena);
            if second.len() == 7_206_168_928 {
                let bonsai_ready = ai.load_coding_bank(second, &mut second_arena[..1280 * 1024 * 1024]);
                output_text(if bonsai_ready {
                    b"[AI] native coding model verified and ready\n"
                } else {
                    b"[AI] native coding model verification failed\n"
                });
            }
            ready
        });
        if ready {
            output_text(if info.worker_bridge == 0 {
                b"[AI] MP startup bridge unavailable; single-core fallback\n"
            } else { b"[AI] MP startup bridge discovered\n" });
        }
        output_text(if ready {
            b"[AI] native Hermes verified and ready\n"
        } else {
            b"[AI] native Hermes verification failed\n"
        });
    }
    runtime::ai::paired_widget::MODEL_FREE.store(info.model_bytes == 0 && !cfg!(feature="installer"), core::sync::atomic::Ordering::Release);
    initialize_image_model(info);
    console::initialize(system::SystemSnapshot::new(info, devices));
    crash::set_phase(crash::CrashPhase::Input);
}

// ------------------------=
// FUNC: image_clock_ns
// DESC: Supplies the optional image worker with a lock-free native monotonic clock.
// ------------------=
extern "C" fn image_clock_ns()->u64 {runtime::ai::qwen::workers::clock_ns()}

// ------------------------=
// FUNC: initialize_image_model
// DESC: Registers only the loader's independent optional SDXL resources without changing any text or speech model.
// ------------------=
fn initialize_image_model(info:&BootInfo) {
    runtime::ai::image_generation::backend::record_boot_status(info.image_model_status);
    if info.image_model_status!=1 || info.image_model_address==0 || info.image_work_address==0
        || info.image_model_bytes<1024*1024 || info.image_model_bytes>8*1024*1024*1024
        || info.image_work_bytes!=8*1024*1024*1024 {return;}
    // SAFETY: versioned boot handoff reserves these separate regions for the image
    // engine only. configure validates disjoint ranges and retains sole ownership.
    let ready=unsafe {
        runtime::ai::image_generation::backend::configure(
            core::slice::from_raw_parts(info.image_model_address as *const u8,info.image_model_bytes as usize),
            core::slice::from_raw_parts_mut(info.image_work_address as *mut u8,info.image_work_bytes as usize),
            image_clock_ns,runtime::ai::qwen::workers::infinity_image_parallel).is_ok()
    };
    output_text(if ready {b"[AI] SDXL-Lightning image model resources ready\n"}
        else {b"[AI] SDXL-Lightning image model unavailable\n"});
}

// ------------------------=
// FUNC: output_text
// DESC: Implements the output text operation.
// ------------------=
pub fn output_text(bytes: &[u8]) {
    unsafe {
        output::write(bytes);
    }
}

#[cfg(target_arch = "x86_64")]
// ------------------------=
// FUNC: expected_architecture
// DESC: Implements the expected architecture operation.
// ------------------=
const fn expected_architecture() -> u32 {
    boot_info::ARCH_X86_64
}

#[cfg(target_arch = "x86")]
// ------------------------=
// FUNC: expected_architecture
// DESC: Implements the expected architecture operation.
// ------------------=
const fn expected_architecture() -> u32 {
    boot_info::ARCH_X86
}

#[cfg(target_arch = "aarch64")]
// ------------------------=
// FUNC: expected_architecture
// DESC: Implements the expected architecture operation.
// ------------------=
const fn expected_architecture() -> u32 {
    boot_info::ARCH_AARCH64
}

#[panic_handler]
// ------------------------=
// FUNC: panic
// DESC: Implements the panic operation.
// ------------------=
fn panic(info: &PanicInfo) -> ! {
    crash::fatal_panic(info)
}
