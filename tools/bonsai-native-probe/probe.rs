//! Disposable freestanding production-engine timing, separate from installed acceptance.
#![no_std]
#![allow(dead_code,unexpected_cfgs)]
#[path="../../kernel/runtime/ai/qwen/mod.rs"] mod qwen;
use qwen::{bonsai,gguf,transformer,workers};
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
// DESC: Times a fixed committed prefix and eight greedy tokens through the real ARM engine and matrix reactor.
// ------------------=
#[no_mangle]
pub extern "C" fn probe_main() {
    unsafe{workers::initialize(probe_bridge());}
    let start=workers::clock_ns();while workers::online()!=6 {assert!(workers::clock_ns()-start<5_000_000_000);core::hint::spin_loop();}
    let bytes=unsafe{core::slice::from_raw_parts(0x80000000 as *const u8,7_206_168_928)};
    let memory=unsafe{core::slice::from_raw_parts_mut(0x280000000 as *mut f32,bonsai::required_floats())};
    let mut engine=bonsai::Engine::new(gguf::Model::parse(bytes).unwrap(),memory).unwrap();
    record(0,&[workers::online() as u64,bonsai::required_floats() as u64]);
    #[cfg(bonsai_prefill_probe)]
    { probe_prefill(&mut engine); record(4,&[1]); unsafe { probe_finish() } }
    let mut token=9419u32;
    for index in 0..10 {
        let start=workers::clock_ns();let mut times=[0u64;32];let mut calls=[0u64;32];let mut maxima=[0u64;32];
        engine.begin_with_prediction(token,index!=0).unwrap();
        loop {
            let phase=engine.acceptance_phase();let before=workers::clock_ns();let progress=engine.step().unwrap();
            let duration=workers::clock_ns()-before;times[phase]+=duration;maxima[phase]=maxima[phase].max(duration);calls[phase]+=1;
            match progress {
                transformer::Progress::Working=>(),
                transformer::Progress::Prefilled=>{assert!(index==0);token=11;break;},
                transformer::Progress::Token(value)=>{if index==1{assert_eq!(value,353);}token=value;break;},
                _=>panic!("unexpected engine boundary"),
            }
            assert!(workers::clock_ns()-start<180_000_000_000);
        }
        let elapsed=workers::clock_ns()-start;
        assert_eq!(token, [11,353,2688,264,5286,303,279,3694,314,279][index]);
        record(1,&[index as u64,token as u64,elapsed]);record(2,&times);record(3,&calls);record(6,&maxima);
    }
    record(4,&[1]);unsafe{probe_finish()}
}

// ------------------------=
// FUNC: finish_prefill_probe
// DESC: Advances one native token or atomic batch under a bounded deadline and checks its explicit completion state.
// ------------------=
#[cfg(bonsai_prefill_probe)]
fn finish_prefill_probe(engine: &mut bonsai::Engine<'_, '_>, predict: bool) -> u32 {
    let start = workers::clock_ns();
    loop {
        match engine.step().unwrap() {
            transformer::Progress::Working => (),
            transformer::Progress::Prefilled => { assert!(!predict); return 0; },
            transformer::Progress::Token(token) => { assert!(predict); return token; },
            _ => panic!("invalid prefill boundary"),
        }
        assert!(workers::clock_ns() - start < 180_000_000_000);
    }
}

// ------------------------=
// FUNC: probe_prefill
// DESC: Compares sequential and batched prompt work on the same warmed native engine and requires identical final logit bits.
// ------------------=
#[cfg(bonsai_prefill_probe)]
fn probe_prefill(engine: &mut bonsai::Engine<'_, '_>) {
    let tokens = [9419u32, 11, 353, 2688, 264, 5286, 303, 279, 3694, 314, 279, 9419,
                  11, 353, 2688, 264, 5286, 303, 279, 3694, 314, 279, 9419, 11,
                  353, 2688, 264, 5286, 303, 279];
    engine.begin_with_prediction(tokens[0], false).unwrap(); finish_prefill_probe(engine, false);
    let mut previous = 0u64;
    for run in 0..4 {
        let mode = if run == 0 || run == 3 { 0 } else { 1 };
        engine.reset();
        let start = workers::clock_ns();
        if mode == 0 {
            for &token in &tokens { engine.begin_with_prediction(token, false).unwrap(); finish_prefill_probe(engine, false); }
        } else {
            for group in tokens.chunks_exact(3) { assert_eq!(engine.begin_prefill(group), Ok(3)); finish_prefill_probe(engine, false); }
        }
        let prefill = workers::clock_ns() - start;
        assert_eq!(engine.committed_prefix(), tokens.len());
        engine.begin(9419).unwrap(); let token = finish_prefill_probe(engine, true);
        let mut fingerprint = 0xcbf29ce484222325u64;
        for value in engine.acceptance_logits() { fingerprint = (fingerprint ^ value.to_bits() as u64).wrapping_mul(0x100000001b3); }
        if run != 0 { assert_eq!(fingerprint, previous); }
        previous = fingerprint;
        record(5, &[mode, tokens.len() as u64, prefill, workers::clock_ns() - start, fingerprint, token as u64]);
    }
}
