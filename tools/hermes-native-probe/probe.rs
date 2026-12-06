//! Disposable freestanding production-engine timing, separate from installed acceptance.
#![no_std]
#![allow(dead_code,unexpected_cfgs)]
#[path="../../kernel/runtime/ai/qwen/mod.rs"] mod qwen;
use qwen::{service,workers};
#[path="../../kernel/core/memory.rs"] mod native_memory;
// ------------------------=
// FUNC: memcpy
// DESC: Uses the production freestanding copy implementation, including its alignment behavior and cost.
// ------------------=
#[no_mangle]
pub unsafe extern "C" fn memcpy(destination:*mut u8,source:*const u8,count:usize)->*mut u8 {
    native_memory::copy(destination,source,count);destination
}
// ------------------------=
// FUNC: memmove
// DESC: Uses production overlap-safe memory movement in the native engine probe.
// ------------------=
#[no_mangle]
pub unsafe extern "C" fn memmove(destination:*mut u8,source:*const u8,count:usize)->*mut u8 {
    native_memory::move_bytes(destination,source,count);destination
}
// ------------------------=
// FUNC: memset
// DESC: Uses production memory initialization instead of a host or compiler-vectorized surrogate.
// ------------------=
#[no_mangle]
pub unsafe extern "C" fn memset(destination:*mut u8,value:i32,count:usize)->*mut u8 {
    native_memory::fill(destination,value as u8,count);destination
}
// These unused service adapters make the complete production module tree compile;
// the benchmark calls Engine directly and never reads account preferences.
mod storage {
    pub mod object {pub const DEFAULT_PROMPT_CONTEXT:&[u8]=b"[]";pub const PROMPT_CONTEXT_PATH:&[u8]=b"";}
    // ------------------------=
    // FUNC: object_read_path
    // DESC: Refuses storage access in this engine-only probe.
    // ------------------=
    pub fn object_read_path(_: &[u8],_:Option<u32>,_:&mut[u8])->Result<((),usize),()> {Err(())}
}
mod runtime {pub mod ai {pub mod hermes_profile {
    // ------------------------=
    // FUNC: prompt_preferences
    // DESC: Refuses account context in this engine-only probe.
    // ------------------=
    pub fn prompt_preferences(_: &[u8])->Result<&str,()> {Err(())}
}}}
unsafe extern "C" {
    // ------------------------=
    // FUNC: probe_word
    // DESC: Emits a binary field through the disposable UART adapter.
    // ------------------=
    fn probe_word(value:u64);
    // ------------------------=
    // FUNC: probe_finish
    // DESC: Shuts down only the disposable QEMU guest.
    // ------------------=
    fn probe_finish()->!;
    // ------------------------=
    // FUNC: probe_bridge
    // DESC: Supplies a native AP startup bridge without firmware or host threads.
    // ------------------=
    fn probe_bridge()->u64;
}
// ------------------------=
// FUNC: record
// DESC: Serializes fixed binary records; timing assertions never depend on prose.
// ------------------=
fn record(kind:u64,values:&[u64]) {unsafe{probe_word(0x424f4e5341493031);probe_word(kind);probe_word(values.len() as u64);for &v in values {probe_word(v);}}}
// ------------------------=
// FUNC: panic
// DESC: Marks a failed native assertion and powers off without claiming completion.
// ------------------=
#[panic_handler]
fn panic(_: &core::panic::PanicInfo)->! {record(9,&[1]);unsafe{probe_finish()}}
// ------------------------=
// FUNC: probe_main
// DESC: Measures full Hermes conversations and retained-prefix behavior on the real soft-float target.
// ------------------=
#[no_mangle]
pub extern "C" fn probe_main() {
    unsafe{workers::initialize(probe_bridge());}
    let started=workers::clock_ns();
    while workers::online()!=6 {assert!(workers::clock_ns()-started<5_000_000_000);core::hint::spin_loop();}
    let bytes=unsafe{core::slice::from_raw_parts(0x80000000 as *const u8,2_019_373_888)};
    let arena=unsafe{core::slice::from_raw_parts_mut(0x140000000 as *mut u8,1280*1024*1024)};
    let mut service=service::Service::load_hermes(bytes,arena).unwrap();
    record(0,&[workers::online() as u64]);
    for (index,prompt) in [b"hello".as_slice(),b"Reply with only the word Hello.",b"What is two plus two? Give only the answer."].iter().enumerate() {
        let start=workers::clock_ns();service.submit(prompt).unwrap();
        let reused=service.reused_tokens;let prefill=service.prefill_tokens;
        if index>0 {assert!(reused>0);}
        let mut first=0;let mut last=0;let mut tokens=0;
        while service.busy() {
            if service.poll().unwrap() {
                last=workers::clock_ns()-start;if tokens==0 {first=last;}tokens+=1;
                assert!(tokens<=128);
            }
            assert!(workers::clock_ns()-start<120_000_000_000);
        }
        assert!(service.completed());assert!(tokens>0);assert!(!service.output().is_empty());
        record(1,&[index as u64,reused as u64,prefill as u64,tokens,first,last,workers::clock_ns()-start,service.output().len() as u64]);
        let (profile,worker)=service.profile();record(2,&profile.phase_ns);record(3,&profile.phase_calls);record(5,&worker);
        for chunk in service.output().chunks(192) {
            let mut packed=[0u64;25];packed[0]=chunk.len() as u64;
            for (i,value) in chunk.iter().enumerate() {packed[1+i/8]|=(*value as u64)<<((i%8)*8);}
            record(6,&packed[..1+(chunk.len()+7)/8]);
        }
    }
    service.submit(b"Give a detailed explanation of gravity.").unwrap();
    for _ in 0..100 {service.poll().unwrap();}
    service.cancel();assert!(!service.busy());
    record(4,&[1]);unsafe{probe_finish()}
}
