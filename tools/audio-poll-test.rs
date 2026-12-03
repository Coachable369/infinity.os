//! Executes the production audio adapter with deterministic hardware and time seams.
#![allow(dead_code)]
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
static NOW: AtomicU64 = AtomicU64::new(0);
static CLOCK_VALID: AtomicBool = AtomicBool::new(true);
static READS: AtomicUsize = AtomicUsize::new(0);
static POSITIONS: AtomicUsize = AtomicUsize::new(0);
static REENTER: AtomicBool = AtomicBool::new(false);
static REENTER_DISCARD: AtomicBool = AtomicBool::new(false);
static REENTER_HANDOFF: AtomicBool = AtomicBool::new(false);
static HANDOFF_GRANTS: AtomicUsize = AtomicUsize::new(0);
static HANDOFF: std::sync::Mutex<Option<handoff::Handoff>> = std::sync::Mutex::new(None);
static CAPTURE_STARTS: AtomicUsize = AtomicUsize::new(0);
static CAPTURE_STOPS: AtomicUsize = AtomicUsize::new(0);
static DISCARDS: AtomicUsize = AtomicUsize::new(0);
static DISCARD_FAULT: AtomicBool = AtomicBool::new(false);
const OWNER: execution::SecurityIdentity = execution::SecurityIdentity([1; 16]);
#[path = "../kernel/runtime/execution.rs"] pub mod execution;
#[path = "../kernel/runtime/capability.rs"] pub mod capability;
#[path = "../kernel/runtime/audio.rs"] pub mod audio_contract;
#[path = "../kernel/drivers/audio.rs"] mod audio;
#[path = "../kernel/runtime/voice_identity_handoff.rs"] mod handoff;
pub use runtime::iop;

mod boot_info { pub struct BootInfo { pub boot_reserved: u32 } }
mod output {
    // ------------------------=
    // FUNC: write
    // DESC: Discards diagnostics so prose is never a behavioral test oracle.
    // ------------------=
    pub unsafe fn write(_: &[u8]) {}
}
mod ui { pub mod performance {
    // ------------------------=
    // FUNC: monotonic_ns
    // DESC: Supplies explicit test time without sleeping or depending on input events.
    // ------------------=
    pub fn monotonic_ns() -> Option<u64> {
        crate::CLOCK_VALID.load(crate::Ordering::SeqCst)
            .then(|| crate::NOW.load(crate::Ordering::SeqCst))
    }
} }
mod runtime {
    pub use crate::{audio_contract as audio, capability, execution};
    pub struct Runtime { pub capabilities: capability::CapabilityManager }
    static RUNTIME: std::sync::Mutex<Runtime> = std::sync::Mutex::new(Runtime {
        capabilities: capability::CapabilityManager::new(),
    });
    // ------------------------=
    // FUNC: with_runtime
    // DESC: Runs real capability validation under one deterministic runtime owner.
    // ------------------=
    pub fn with_runtime<T>(action: impl FnOnce(&mut Runtime) -> T) -> Option<T> {
        Some(action(&mut RUNTIME.lock().unwrap()))
    }
    pub mod iop {
        use super::execution::SecurityIdentity;
        pub const IOP_VERSION: u16 = 1;
        #[derive(PartialEq)] pub enum MessageType { Request }
        pub enum OperationId { AudioTone, AudioCaptureStart, AudioPlaybackStart }
        pub struct Header {
            pub protocol_version: u16, pub schema_version: u16, pub message_type: MessageType,
            pub caller_identity: SecurityIdentity, pub payload_length: usize,
            pub deadline: u64, pub operation_type_id: u32, pub capability_ref: u64,
        }
        pub struct IopMessage { pub header: Header }
        impl IopMessage {
            // ------------------------=
            // FUNC: request
            // DESC: Supplies only the typed envelope; production AudioStream validates its authority and deadline.
            // ------------------=
            pub fn request(operation: OperationId, _: u64, caller: SecurityIdentity,
                capability: u64, deadline: u64, _: u64, payload: &[u8]) -> Result<Self, ()> {
                Ok(Self { header: Header { protocol_version: IOP_VERSION, schema_version: 1,
                    message_type: MessageType::Request, caller_identity: caller,
                    payload_length: payload.len(), deadline,
                    operation_type_id: operation as u32, capability_ref: capability } })
            }
        }
    }
}
mod hda {
    pub const SAMPLES: usize = 9600;
    pub const CAPTURE_FRAMES: usize = 96000;
    pub const CAPTURE_SAMPLES: usize = CAPTURE_FRAMES * 2;
    pub enum Error { Timeout, Unsupported, Busy, Invalid, Dma }
    pub struct Dma;
    impl Dma {
        // ------------------------=
        // FUNC: new
        // DESC: Provides no hardware allocation in the deterministic adapter harness.
        // ------------------=
        pub const fn new() -> Self { Self }
    }
    pub struct Hda {
        pub sample_rate: u32, pub capturing: bool, pub playing: bool,
        sample: i16, origin_ns: u64, consumed_frames: u64,
    }
    pub struct Progress { pub played_bytes: u32, pub complete: bool }
    impl Hda {
        // ------------------------=
        // FUNC: initialize
        // DESC: Attaches a finite mock device while leaving the real adapter state machine intact.
        // ------------------=
        pub unsafe fn initialize(_: usize, _: *mut Dma) -> Result<Self, Error> {
            Ok(Self { sample_rate: 48000, capturing: false, playing: false,
                sample: 0, origin_ns: 0, consumed_frames: 0 })
        }
        // ------------------------=
        // FUNC: capture_available
        // DESC: Exposes the deterministic microphone route.
        // ------------------=
        pub fn capture_available(&self) -> bool { true }
        // ------------------------=
        // FUNC: start_capture
        // DESC: Starts a fresh mock DMA generation without changing the test clock.
        // ------------------=
        pub unsafe fn start_capture(&mut self) -> Result<(), Error> {
            crate::CAPTURE_STARTS.fetch_add(1, crate::Ordering::SeqCst);
            self.capturing = true; self.sample = 0; self.consumed_frames = 0;
            self.origin_ns = crate::NOW.load(crate::Ordering::SeqCst).saturating_sub(1_000_000);
            Ok(())
        }
        // ------------------------=
        // FUNC: read_capture
        // DESC: Counts actual hardware access and returns ordered stereo frames, optionally attempting reentrant service.
        // ------------------=
        pub unsafe fn read_capture(&mut self, out: &mut [i16]) -> Result<usize, Error> {
            assert!(self.capturing);
            crate::READS.fetch_add(1, crate::Ordering::SeqCst);
            if crate::REENTER.swap(false, crate::Ordering::SeqCst) {
                let now = crate::NOW.fetch_add(1_000_000, crate::Ordering::SeqCst);
                crate::audio::poll();
                crate::NOW.store(now, crate::Ordering::SeqCst);
            }
            if crate::REENTER_HANDOFF.swap(false, crate::Ordering::SeqCst) {
                assert_eq!(crate::handoff_poll(crate::NOW.load(crate::Ordering::SeqCst)), crate::handoff::Status::Waiting);
                assert_eq!(crate::HANDOFF.lock().unwrap().as_ref().unwrap().capability(), None);
                assert_eq!(crate::HANDOFF_GRANTS.load(crate::Ordering::SeqCst), 0);
            }
            let now = crate::NOW.load(crate::Ordering::SeqCst);
            let produced = now.saturating_sub(self.origin_ns) * u64::from(self.sample_rate) / 1_000_000_000;
            let frames = produced.saturating_sub(self.consumed_frames).min(out.len() as u64 / 2) as usize;
            for frame in out[..frames * 2].chunks_exact_mut(2) {
                frame.fill(self.sample); self.sample = (self.sample + 1) % 20000;
            }
            self.consumed_frames += frames as u64;
            Ok(frames * 2)
        }
        // ------------------------=
        // FUNC: discard_capture_pending
        // DESC: Drops completed mock DMA frames and verifies reentrant callers cannot cross the adapter's ownership lock.
        // ------------------=
        pub unsafe fn discard_capture_pending(&mut self) -> Result<usize, Error> {
            assert!(self.capturing);
            crate::DISCARDS.fetch_add(1, crate::Ordering::SeqCst);
            if crate::DISCARD_FAULT.swap(false, crate::Ordering::SeqCst) { return Err(Error::Dma); }
            if crate::REENTER_DISCARD.swap(false, crate::Ordering::SeqCst) {
                assert_eq!(crate::audio::discard_capture_pending(crate::OWNER), None);
            }
            let now = crate::NOW.load(crate::Ordering::SeqCst);
            let produced = now.saturating_sub(self.origin_ns) * u64::from(self.sample_rate) / 1_000_000_000;
            let frames = produced.saturating_sub(self.consumed_frames);
            self.sample = ((self.sample as u64 + frames) % 20000) as i16;
            self.consumed_frames = produced;
            Ok(frames as usize * 2)
        }
        // ------------------------=
        // FUNC: stop_capture
        // DESC: Records that the production adapter stopped capture after a terminal state.
        // ------------------=
        pub unsafe fn stop_capture(&mut self) {
            crate::CAPTURE_STOPS.fetch_add(1, crate::Ordering::SeqCst);
            self.capturing = false;
        }
        // ------------------------=
        // FUNC: start
        // DESC: Starts mock playback for deadline and revocation tests.
        // ------------------=
        pub unsafe fn start(&mut self, _: &[i16]) -> Result<(), Error> { self.playing = true; Ok(()) }
        // ------------------------=
        // FUNC: start_resident
        // DESC: Implements the resident playback hardware seam without altering queue semantics.
        // ------------------=
        pub unsafe fn start_resident(&mut self, samples: &'static [i16], clock: fn() -> Option<u64>) -> Result<(), Error> {
            clock().ok_or(Error::Invalid)?;
            self.start(samples)
        }
        // ------------------------=
        // FUNC: position
        // DESC: Counts hardware playback reads independently of any rendering or pointer work.
        // ------------------=
        pub unsafe fn position(&self) -> Result<u32, Error> {
            crate::POSITIONS.fetch_add(1, crate::Ordering::SeqCst); Ok(0)
        }
        // ------------------------=
        // FUNC: resident_progress
        // DESC: Leaves resident audio pending until explicit cancellation in these capture-focused tests.
        // ------------------=
        pub unsafe fn resident_progress(&self) -> Result<Progress, Error> {
            self.position()?; Ok(Progress { played_bytes: 0, complete: false })
        }
        // ------------------------=
        // FUNC: stop
        // DESC: Records that the adapter ended hardware playback.
        // ------------------=
        pub unsafe fn stop(&mut self) { self.playing = false; }
    }
    // ------------------------=
    // FUNC: capture_fault_is_recoverable
    // DESC: Preserves the hardware error contract for the production adapter.
    // ------------------=
    pub fn capture_fault_is_recoverable(error: Error) -> bool { matches!(error, Error::Dma) }
    // ------------------------=
    // FUNC: tone_at_rate
    // DESC: Supplies finite deterministic tone samples without testing synthesis here.
    // ------------------=
    pub fn tone_at_rate(samples: &mut [i16], _: u32) -> Result<(), Error> { samples.fill(1); Ok(()) }
}

// ------------------------=
// FUNC: grant
// DESC: Issues real bounded capability authority to the fixture owner.
// ------------------=
fn grant(kind: capability::CapabilityType) -> u64 {
    let now = NOW.load(Ordering::SeqCst) / 1_000_000_000;
    runtime::with_runtime(|r| r.capabilities.grant(kind, 0, 1, 0, OWNER, OWNER, Some(now + 60), 0).unwrap()).unwrap()
}
// ------------------------=
// FUNC: capture
// DESC: Starts actual adapter capture with a fresh authorized native stream.
// ------------------=
fn capture(now: u64) -> u64 {
    CLOCK_VALID.store(true, Ordering::SeqCst); NOW.store(now, Ordering::SeqCst);
    let cap = grant(capability::CapabilityType::AudioInput);
    assert!(audio::capture(OWNER, cap)); cap
}
// ------------------------=
// FUNC: trace
// DESC: Feeds identical elapsed times with different event-loop counts and returns actual delivered PCM and hardware work.
// ------------------=
fn trace(repeats: usize, stride_ms: usize, start: u64) -> (Vec<i16>, usize) {
    capture(start); READS.store(0, Ordering::SeqCst);
    for ms in (0..100).step_by(stride_ms) {
        NOW.store(start + ms as u64 * 1_000_000, Ordering::SeqCst);
        for _ in 0..repeats { audio::poll(); }
    }
    NOW.store(start + 99_000_000, Ordering::SeqCst); audio::poll();
    let status = audio::capture_status().unwrap();
    assert_eq!(status.state, audio_contract::CaptureState::Recording);
    assert_eq!(status.frames, 4800);
    let mut pcm = vec![0; 4800];
    assert_eq!(audio::read_capture(OWNER, &mut pcm), pcm.len());
    let reads = READS.load(Ordering::SeqCst);
    assert!(audio::stop_capture(OWNER)); (pcm, reads)
}
// ------------------------=
// FUNC: actual_adapter_time_cadence_and_authority
// DESC: Exercises real poll dispatch, event-count independence, stream resets, lock contention, clock faults, deadlines, and revocation.
// ------------------=
#[test]
fn actual_adapter_time_cadence_and_authority() {
    use audio_contract::{CaptureState, PlaybackState};
    audio::initialize(&boot_info::BootInfo { boot_reserved: 1 });
    let idle = trace(200, 1, 1_000_000_000);
    let pointer_busy = trace(1, 1, 2_000_000_000);
    assert_eq!(idle, pointer_busy);
    assert_eq!(idle.1, 100);
    let slow_presentation = trace(1, 10, 2_200_000_000);
    assert_eq!(idle.0, slow_presentation.0);
    assert_eq!(slow_presentation.1, 11);

    capture(3_000_000_000); READS.store(0, Ordering::SeqCst);
    audio::poll();
    NOW.fetch_add(999_999, Ordering::SeqCst); audio::poll();
    assert_eq!(READS.load(Ordering::SeqCst), 1);
    NOW.fetch_add(1, Ordering::SeqCst);
    REENTER.store(true, Ordering::SeqCst); audio::poll();
    assert_eq!(READS.load(Ordering::SeqCst), 2);
    NOW.fetch_add(1_000_000, Ordering::SeqCst); audio::poll();
    assert_eq!(READS.load(Ordering::SeqCst), 3);
    NOW.fetch_add(100_000_000, Ordering::SeqCst); audio::poll();
    for _ in 0..100 { audio::poll(); }
    assert_eq!(READS.load(Ordering::SeqCst), 4, "no catch-up burst");
    assert!(audio::stop_capture(OWNER));
    capture(NOW.load(Ordering::SeqCst)); audio::poll();
    assert_eq!(READS.load(Ordering::SeqCst), 5, "new stream polls immediately");
    CLOCK_VALID.store(false, Ordering::SeqCst); audio::poll();
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Denied);
    assert_eq!(audio::read_capture(OWNER, &mut [0; 48]), 0);

    capture(4_000_000_000); audio::poll();
    NOW.fetch_sub(1, Ordering::SeqCst); audio::poll();
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Denied);
    let cap = capture(5_000_000_000); audio::poll();
    runtime::with_runtime(|r| r.capabilities.revoke(cap).unwrap());
    assert_eq!(audio::read_capture(OWNER, &mut [0; 48]), 0,
        "cadence never bypasses immediate consumer authority checks");
    NOW.fetch_add(1_000_000, Ordering::SeqCst); audio::poll();
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Denied);

    capture(6_000_000_000);
    for ms in (0..=3000).step_by(100) { NOW.store(6_000_000_000 + ms * 1_000_000, Ordering::SeqCst); audio::poll(); }
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Complete);

    NOW.store(10_000_000_000, Ordering::SeqCst);
    let cap = grant(capability::CapabilityType::AudioOutput);
    assert!(audio::tone(OWNER, cap)); POSITIONS.store(0, Ordering::SeqCst);
    audio::poll(); for _ in 0..100 { audio::poll(); }
    assert_eq!(POSITIONS.load(Ordering::SeqCst), 1);
    NOW.store(12_000_000_000, Ordering::SeqCst); audio::poll();
    assert_eq!(audio::playback_state(), Some(PlaybackState::Complete));
    let cap = grant(capability::CapabilityType::AudioOutput);
    assert!(audio::tone(OWNER, cap));
    CLOCK_VALID.store(false, Ordering::SeqCst); audio::poll();
    assert_eq!(audio::playback_state(), Some(PlaybackState::Denied));
    discard_capture_boundary_tests();
    visual_meter_isolation();
    saved_sample_handoff_stops_hardware_before_recognition_authority();
}

struct HandoffBackend;
impl handoff::Backend for HandoffBackend {
    // ------------------------=
    // FUNC: stop_capture
    // DESC: Confirms production adapter closure while treating lock contention and a live stream as pending.
    // ------------------=
    fn stop_capture(&mut self) -> bool {
        audio::stop_capture(OWNER) || audio::capture_status().is_some_and(|status|
            status.state != audio_contract::CaptureState::Recording)
    }
    // ------------------------=
    // FUNC: grant
    // DESC: Issues separate bounded recognition authority through the actual capability manager only after quiescence.
    // ------------------=
    fn grant(&mut self, deadline_ns: u64) -> Option<u64> {
        let expires = deadline_ns / 1_000_000_000;
        let cap = runtime::with_runtime(|r| r.capabilities.grant(capability::CapabilityType::AudioInput,
            0, 1, 0, OWNER, OWNER, Some(expires), 0).ok()).flatten();
        if cap.is_some() { HANDOFF_GRANTS.fetch_add(1, Ordering::SeqCst); }
        cap
    }
    // ------------------------=
    // FUNC: retire
    // DESC: Revokes only the helper's one-shot recognition authority through native leaf retirement.
    // ------------------=
    fn retire(&mut self, cap: u64) {
        runtime::with_runtime(|r| r.capabilities.retire_leaf(cap, OWNER).unwrap());
    }
}

// ------------------------=
// FUNC: handoff_poll
// DESC: Advances the production login handoff with the real adapter and capabilities, including reentrant hardware service.
// ------------------=
fn handoff_poll(now: u64) -> handoff::Status {
    HANDOFF.lock().unwrap().as_mut().unwrap().poll(now, &mut HandoffBackend)
}

// ------------------------=
// FUNC: saved_sample_handoff_stops_hardware_before_recognition_authority
// DESC: Requires acknowledged capture stop before recognition authority, preserves saved PCM, and proves hardware remains idle after lease retirement.
// ------------------=
fn saved_sample_handoff_stops_hardware_before_recognition_authority() {
    use capability::{CapabilityError, CapabilityType};
    let capture_cap = capture(40_000_000_000);
    audio::poll();
    let mut saved = [0; 48];
    assert_eq!(audio::read_capture(OWNER, &mut saved), saved.len());
    assert_eq!(saved, core::array::from_fn(|i| i as i16));
    let original = saved;
    let now = 40_001_000_000;
    let phase_deadline = now + 45_000_000_000;
    NOW.store(now, Ordering::SeqCst);
    let mut gate = handoff::Handoff::new();
    assert!(gate.begin(now, phase_deadline));
    *HANDOFF.lock().unwrap() = Some(gate);
    HANDOFF_GRANTS.store(0, Ordering::SeqCst);
    let starts = CAPTURE_STARTS.load(Ordering::SeqCst);
    let stops = CAPTURE_STOPS.load(Ordering::SeqCst);
    REENTER_HANDOFF.store(true, Ordering::SeqCst);
    audio::poll(); // The real adapter lock refuses stop; the helper must not issue ASR authority.
    assert!(!REENTER_HANDOFF.load(Ordering::SeqCst));
    assert_eq!(audio::capture_status().unwrap().state, audio_contract::CaptureState::Recording);
    assert_eq!(CAPTURE_STOPS.load(Ordering::SeqCst), stops);
    runtime::with_runtime(|r| assert_eq!(r.capabilities.validate(capture_cap, OWNER,
        CapabilityType::AudioInput, 0, 1, 0, now / 1_000_000_000), Ok(())));

    let handoff::Status::Ready(recognition_cap) = handoff_poll(now + 1) else { panic!("Capture handoff did not complete"); };
    assert_ne!(recognition_cap, capture_cap);
    assert_eq!(HANDOFF_GRANTS.load(Ordering::SeqCst), 1);
    assert_eq!(CAPTURE_STOPS.load(Ordering::SeqCst), stops + 1);
    assert_eq!(audio::capture_status().unwrap().state, audio_contract::CaptureState::Cancelled);
    let reads = READS.load(Ordering::SeqCst);
    for elapsed in [1_000_000, 2_000_000, 1_000_000_000, 10_000_000_000, 30_000_000_000] {
        NOW.store(now + elapsed, Ordering::SeqCst);
        audio::poll();
        assert_eq!(audio::read_capture(OWNER, &mut [0; 48]), 0);
        assert!(!audio::renew_capture(OWNER, recognition_cap));
        assert_eq!(handoff_poll(now + elapsed), handoff::Status::Ready(recognition_cap));
    }
    assert_eq!(READS.load(Ordering::SeqCst), reads);
    assert_eq!(CAPTURE_STARTS.load(Ordering::SeqCst), starts);
    assert_eq!(CAPTURE_STOPS.load(Ordering::SeqCst), stops + 1);
    assert_eq!(HANDOFF_GRANTS.load(Ordering::SeqCst), 1);
    assert!(!audio::stop_capture(OWNER));
    runtime::with_runtime(|r| {
        let now = NOW.load(Ordering::SeqCst) / 1_000_000_000;
        assert_eq!(r.capabilities.validate(capture_cap, OWNER, CapabilityType::AudioInput, 0, 1, 0, now), Err(CapabilityError::Unknown));
        assert_eq!(r.capabilities.validate(recognition_cap, OWNER, CapabilityType::AudioInput, 0, 1, 0, now), Ok(()));
        assert_eq!(r.capabilities.validate(recognition_cap, execution::SecurityIdentity([2; 16]), CapabilityType::AudioInput, 0, 1, 0, now), Err(CapabilityError::Denied));
        let expires = r.capabilities.get(recognition_cap).unwrap().expires_at.unwrap();
        assert!(expires * 1_000_000_000 <= phase_deadline);
        assert_eq!(r.capabilities.validate(recognition_cap, OWNER, CapabilityType::AudioInput, 0, 1, 0, expires), Err(CapabilityError::Expired));
    });
    HANDOFF.lock().unwrap().as_mut().unwrap().retire(&mut HandoffBackend);
    assert_eq!(HANDOFF.lock().unwrap().as_ref().unwrap().capability(), None);
    runtime::with_runtime(|r| assert_eq!(r.capabilities.validate(recognition_cap, OWNER,
        CapabilityType::AudioInput, 0, 1, 0, NOW.load(Ordering::SeqCst) / 1_000_000_000), Err(CapabilityError::Unknown)));
    assert_eq!(saved, original);
    *HANDOFF.lock().unwrap() = None;
}

// ------------------------=
// FUNC: visual_meter_isolation
// DESC: Proves waveform observation preserves existing meter peaks, PCM, hardware lifetime and immediate capability revocation.
// ------------------=
fn visual_meter_isolation() {
    assert_eq!(audio::take_meter_peak_for(OWNER), None);
    let cap = capture(30_000_000_000);
    audio::take_meter_peak();
    assert_eq!(audio::take_meter_peak_for(OWNER), Some(0));
    let starts = CAPTURE_STARTS.load(Ordering::SeqCst);
    let stops = CAPTURE_STOPS.load(Ordering::SeqCst);
    audio::poll();
    assert_eq!(audio::take_meter_peak_for(execution::SecurityIdentity([2;16])), None);
    let peak = audio::take_meter_peak_for(OWNER).unwrap();
    assert!(peak > 0);
    assert_eq!(audio::take_meter_peak(), peak);
    assert_eq!(audio::take_meter_peak_for(OWNER), Some(0));
    let mut pcm = [0;48];
    assert_eq!(audio::read_capture(OWNER,&mut pcm), 48);
    assert_eq!(pcm, core::array::from_fn(|i|i as i16));
    assert_eq!(CAPTURE_STARTS.load(Ordering::SeqCst), starts);
    assert_eq!(CAPTURE_STOPS.load(Ordering::SeqCst), stops);
    CLOCK_VALID.store(false, Ordering::SeqCst);
    assert_eq!(audio::take_meter_peak_for(OWNER), None);
    CLOCK_VALID.store(true, Ordering::SeqCst);
    runtime::with_runtime(|r|r.capabilities.revoke(cap).unwrap());
    assert_eq!(audio::take_meter_peak_for(OWNER), None);
    assert!(audio::stop_capture(OWNER));
    capture(31_000_000_000);
    assert_eq!(audio::take_meter_peak_for(OWNER), Some(0));
    assert!(audio::stop_capture(OWNER));
    assert_eq!(audio::take_meter_peak_for(OWNER), None);
}

// ------------------------=
// FUNC: discard_capture_boundary_tests
// DESC: Proves muted PCM in both software and unpumped DMA is discarded atomically while the next fresh onset, stream and authority remain intact.
// ------------------=
fn discard_capture_boundary_tests() {
    use audio_contract::CaptureState;
    let cap = capture(20_000_000_000);
    let starts = CAPTURE_STARTS.load(Ordering::SeqCst);
    let stops = CAPTURE_STOPS.load(Ordering::SeqCst);
    let discarded = DISCARDS.load(Ordering::SeqCst);
    NOW.store(20_200_000_000, Ordering::SeqCst);
    audio::poll(); // 9648 old mono samples: more than the controller's one 4800-sample drain.
    NOW.store(20_250_000_000, Ordering::SeqCst); // Another 2400 old frames are still unpumped in DMA.
    assert_eq!(audio::discard_capture_pending(execution::SecurityIdentity([2; 16])), Some(false));
    assert_eq!(DISCARDS.load(Ordering::SeqCst), discarded);
    let mut marker = [0; 1];
    assert_eq!(audio::read_capture(OWNER, &mut marker), 1);
    assert_eq!(marker[0], 0);
    CLOCK_VALID.store(false, Ordering::SeqCst);
    assert_eq!(audio::discard_capture_pending(OWNER), None);
    CLOCK_VALID.store(true, Ordering::SeqCst);
    REENTER_DISCARD.store(true, Ordering::SeqCst);
    assert_eq!(audio::discard_capture_pending(OWNER), Some(true));
    assert_eq!(DISCARDS.load(Ordering::SeqCst), discarded + 1);
    assert_eq!(audio::read_capture(OWNER, &mut [0; 9600]), 0);
    assert_eq!(audio::capture_status().unwrap().frames, 12048);
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Recording);
    assert_eq!(CAPTURE_STARTS.load(Ordering::SeqCst), starts);
    assert_eq!(CAPTURE_STOPS.load(Ordering::SeqCst), stops);

    NOW.store(20_260_000_000, Ordering::SeqCst);
    audio::poll();
    let mut fresh = [0; 480];
    assert_eq!(audio::read_capture(OWNER, &mut fresh), fresh.len());
    assert_eq!(fresh, core::array::from_fn(|index| 12048 + index as i16));
    assert!(audio::renew_capture(OWNER, cap));
    assert_eq!(CAPTURE_STARTS.load(Ordering::SeqCst), starts);

    runtime::with_runtime(|runtime| runtime.capabilities.revoke(cap).unwrap());
    assert_eq!(audio::discard_capture_pending(OWNER), Some(false));
    assert_eq!(DISCARDS.load(Ordering::SeqCst), discarded + 1);
    assert!(audio::stop_capture(OWNER));
    assert_eq!(audio::discard_capture_pending(OWNER), Some(false));
    capture(21_000_000_000);
    DISCARD_FAULT.store(true, Ordering::SeqCst);
    assert_eq!(audio::discard_capture_pending(OWNER), None);
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Overrun);
    assert_eq!(audio::read_capture(OWNER, &mut [0; 48]), 0);
    capture(21_100_000_000);
    assert_eq!(audio::discard_capture_pending(OWNER), Some(true));
    assert_eq!(audio::capture_status().unwrap().state, CaptureState::Recording);
    assert!(audio::stop_capture(OWNER));
}
