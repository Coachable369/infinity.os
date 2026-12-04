//! Production voice-login coordinator with deterministic hardware, ASR and worker boundaries.
//! Real capability validation, PCM conversion, encrypted enrollment and ordered proof remain active.
//! This harness does not execute speech inference or establish physical-device or VM acceptance.
#![allow(dead_code)]
use std::sync::{Mutex, OnceLock};
use infinity_speaker_core::{self as speaker, policy};
const OWNER: execution::SecurityIdentity = execution::SecurityIdentity(*b"VOICEIDENTITY\0\0\0");
const ACCOUNT: identity::StableId = identity::StableId([7; 16]);
const OTHER: identity::StableId = identity::StableId([8; 16]);
const KEY: [u8; 32] = [19; 32];
static SERIAL: Mutex<()> = Mutex::new(());
static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_000_000_000);
#[path = "../kernel/runtime/capability.rs"] mod capability;
#[path = "../kernel/runtime/crypto.rs"] mod crypto;
#[path = "../kernel/runtime/face_login.rs"] mod face_login;
#[path = "../kernel/runtime/voice_identity_login.rs"] mod voice_identity_login;
#[path = "../kernel/runtime/voice_identity_vault.rs"] mod voice_identity_vault;
#[path = "../kernel/runtime/voice_identity_host.rs"] mod voice_identity_host;
#[path = "../kernel/runtime/ai/voice_pcm.rs"] pub mod voice_pcm;
#[path = "../kernel/ui/login_waves.rs"] pub mod login_waves;
#[path = "../kernel/ui/login_voice_feedback.rs"] pub mod login_voice_feedback;
#[path = "../kernel/ui/geometry.rs"] mod geometry;

mod execution { #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct SecurityIdentity(pub [u8; 16]); }
mod identity {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct StableId(pub [u8; 16]);
    #[derive(Clone, Copy, PartialEq, Eq)] pub enum UserState { Active, Disabled }
    pub struct User { pub state: UserState }
    pub struct Profile { pub face_login_enabled: bool }
}
mod ui {
    pub use crate::login_voice_feedback;
    // Presentation-only boundary; no authentication state is implemented here.
    pub mod voice_setup_layout {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Stage { Idle, Ready, Capturing, Comparing, Saved, Verified, Failed(Failure) }
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Failure { Unavailable, Unauthorized, NoEnrollment, Quiet, Clipped, Timeout, AnalysisTimeout, Mismatch, Storage, Worker }
    }
}
mod audio {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CaptureState { Idle, Recording, Complete, Cancelled, Denied, DeviceLost, Overrun }
    #[derive(Clone, Copy, Debug)]
    pub struct CaptureStatus { pub state: CaptureState, pub sample_rate: u32 }
}
struct Identity { enabled: bool }
impl Identity {
    // ------------------------=
    // FUNC: user
    // DESC: Supplies deterministic account activation at the identity boundary.
    // ------------------=
    fn user(&self, id: identity::StableId) -> Option<identity::User> {
        [ACCOUNT, OTHER].contains(&id).then_some(identity::User { state: if self.enabled { identity::UserState::Active } else { identity::UserState::Disabled } })
    }
    // ------------------------=
    // FUNC: user_profile
    // DESC: Enables the biometric policy for the synthetic fixture accounts.
    // ------------------=
    fn user_profile(&self, id: identity::StableId) -> Option<identity::Profile> {
        self.user(id).map(|_| identity::Profile { face_login_enabled: true })
    }
    // ------------------------=
    // FUNC: authenticate
    // DESC: Rejects enrollment password operations outside this login-only harness.
    // ------------------=
    fn authenticate(&mut self, _: identity::StableId, _: &[u8], _: u64) -> Result<(), ()> { Err(()) }
}
struct Nodes;
impl Nodes {
    // ------------------------=
    // FUNC: voice_vault_key
    // DESC: Supplies a private synthetic account key to the real encrypted enrollment codec.
    // ------------------=
    fn voice_vault_key(&self, _: &[u8; 16]) -> Option<[u8; 32]> { Some(KEY) }
}
struct Runtime { capabilities: capability::CapabilityManager, identity: Identity, nodes: Nodes }
static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();
// ------------------------=
// FUNC: with_runtime
// DESC: Serializes the real capability manager behind the production coordinator callback shape.
// ------------------=
fn with_runtime<T>(f: impl FnOnce(&mut Runtime) -> T) -> Option<T> {
    Some(f(&mut RUNTIME.get_or_init(|| Mutex::new(Runtime { capabilities: capability::CapabilityManager::new(), identity: Identity { enabled: true }, nodes: Nodes })).lock().unwrap()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event { Open(u64), StopPending, Stopped, Submitted(u64), Taken(u64), Cancelled(u64), Worker, Face }
struct Fixture {
    capture: bool, capture_cap: u64, capture_ids: Vec<u64>, stop_ready: bool, reads: usize, renews: usize,
    meter_peak: u16, silence: Option<bool>, pcm_at: usize, opened_at: u64, events: Vec<Event>, input: ai::voice_input::InputState, input_cap: u64,
    submitted: Vec<i16>, submit_ids: Vec<u64>, transcript: Vec<u8>, worker_complete: bool,
    worker_pcm: Vec<u8>, workers: usize, faces: usize, face_busy: bool, queue_full: bool,
    input_owner: execution::SecurityIdentity, expire_on_take: Option<u64>, delivery_error: bool,
}
impl Default for Fixture {
    // ------------------------=
    // FUNC: default
    // DESC: Initializes deterministic hardware and worker controls with no active ownership.
    // ------------------=
    fn default() -> Self {
        Self { capture: false, capture_cap: 0, capture_ids: vec![], stop_ready: false, reads: 0, renews: 0,
            meter_peak: 0, silence: None, pcm_at: 0, opened_at: 0, events: vec![], input: ai::voice_input::InputState::Idle, input_cap: 0,
            submitted: vec![], submit_ids: vec![], transcript: b"Hello Infinity".to_vec(), worker_complete: false,
            worker_pcm: vec![], workers: 0, faces: 0, face_busy: false, queue_full: false,
            input_owner: OWNER, expire_on_take: None, delivery_error: false }
    }
}
static FIXTURE: OnceLock<Mutex<Fixture>> = OnceLock::new();
// ------------------------=
// FUNC: fixture
// DESC: Mutates only the deterministic injected boundaries under a serial test lock.
// ------------------=
fn fixture<T>(f: impl FnOnce(&mut Fixture) -> T) -> T { f(&mut FIXTURE.get_or_init(|| Mutex::new(Fixture::default())).lock().unwrap()) }
// ------------------------=
// FUNC: valid_cap
// DESC: Checks actual owner, resource, rights and expiry through the production capability manager.
// ------------------=
fn valid_cap(cap: u64) -> bool {
    valid_for(cap, OWNER)
}
// ------------------------=
// FUNC: valid_for
// DESC: Validates a recorded recognizer owner's independent capability without substituting the login owner.
// ------------------=
fn valid_for(cap: u64, owner: execution::SecurityIdentity) -> bool {
    with_runtime(|r| r.capabilities.validate(cap, owner, capability::CapabilityType::AudioInput, 0, 1, 0, ai::qwen::workers::clock_ns() / 1_000_000_000).is_ok()).unwrap()
}
// ------------------------=
// FUNC: sample
// DESC: Produces distinct deterministic non-silent samples to detect buffer substitution and truncation.
// ------------------=
fn sample(index: usize) -> i16 { 1000 + (index % 1200) as i16 }
// ------------------------=
// FUNC: embedding
// DESC: Supplies a normalized synthetic identity vector without pretending to run speaker inference.
// ------------------=
fn embedding() -> [f32; speaker::DIM] { let mut vector = [0.0; speaker::DIM]; vector[0] = 1.0; vector }

mod storage {
    // ------------------------=
    // FUNC: voice_identity_load
    // DESC: Loads a real encrypted synthetic enrollment bound to the packaged model and requested account.
    // ------------------=
    pub fn voice_identity_load(account: [u8; 16], out: &mut [u8]) -> Result<usize, ()> {
        let mut enrolled = crate::policy::Enrollment::new();
        for _ in 0..crate::policy::COUNT { enrolled.add(crate::embedding()).unwrap(); }
        let mut payload = [0; crate::policy::BYTES]; enrolled.encode(&mut payload).unwrap();
        let model: [u8; 32] = include_bytes!("../build/speaker/models/resnet34.iface")[8..40].try_into().unwrap();
        let record = crate::voice_identity_vault::seal(&crate::KEY, crate::identity::StableId(account), &model, [21; 12], &payload).unwrap();
        out.copy_from_slice(&*record); Ok(record.len())
    }
    // ------------------------=
    // FUNC: voice_identity_commit
    // DESC: Rejects enrollment writes because this harness exercises login only.
    // ------------------=
    pub fn voice_identity_commit(_: [u8; 16], _: &[u8]) -> Result<(), ()> { Err(()) }
    pub mod app_errors {
        // ------------------------=
        // FUNC: record
        // DESC: Discards diagnostic copy; no text is used as a behavioral oracle.
        // ------------------=
        pub fn record(_: &[u8], _: Option<u64>, _: &str, _: std::fmt::Arguments<'_>) -> Result<(), ()> { Ok(()) }
    }
}
mod drivers { pub mod audio {
    use crate::*;
    // ------------------------=
    // FUNC: capture
    // DESC: Admits actual input authority and records the synthetic physical stream opening.
    // ------------------=
    pub fn capture(owner: execution::SecurityIdentity, cap: u64) -> bool {
        assert_eq!(owner, OWNER); assert!(valid_cap(cap));
        fixture(|f| { assert!(!f.capture); f.capture = true; f.capture_cap = cap; f.capture_ids.push(cap); f.pcm_at = 0;
            f.opened_at = ai::qwen::workers::clock_ns(); f.events.push(Event::Open(cap)); }); true
    }
    // ------------------------=
    // FUNC: renew_capture
    // DESC: Counts device renewals and requires the same live microphone capability.
    // ------------------=
    pub fn renew_capture(_: execution::SecurityIdentity, cap: u64) -> bool {
        assert!(valid_cap(cap)); fixture(|f| { assert!(f.capture);
            if f.capture_cap != cap {
                with_runtime(|r| r.capabilities.retire_leaf(f.capture_cap, OWNER).unwrap());
                f.capture_cap = cap;
            }
            f.renews += 1; }); true
    }
    // ------------------------=
    // FUNC: discard_capture_pending
    // DESC: Provides a clean start boundary without changing captured sample content.
    // ------------------=
    pub fn discard_capture_pending(_: execution::SecurityIdentity) -> Option<bool> { Some(true) }
    // ------------------------=
    // FUNC: stop_capture
    // DESC: Models a pending hardware stop separately from confirmed capture shutdown.
    // ------------------=
    pub fn stop_capture(_: execution::SecurityIdentity) -> bool {
        fixture(|f| { if !f.capture { return true; } if !f.stop_ready { f.events.push(Event::StopPending); return false; }
            f.capture = false; f.events.push(Event::Stopped); true })
    }
    // ------------------------=
    // FUNC: capture_status
    // DESC: Reports physical capture state independently from logical capability retirement.
    // ------------------=
    pub fn capture_status() -> Option<crate::audio::CaptureStatus> {
        Some(fixture(|f| crate::audio::CaptureStatus { state: if f.capture { crate::audio::CaptureState::Recording } else { crate::audio::CaptureState::Cancelled }, sample_rate: 16_000 }))
    }
    // ------------------------=
    // FUNC: take_meter_peak_for
    // DESC: Exposes accumulated fixture input only to the owner of a live capture capability.
    // ------------------=
    pub fn take_meter_peak_for(owner: execution::SecurityIdentity) -> Option<u16> {
        fixture(|f| (f.capture && valid_for(f.capture_cap, owner)).then(|| std::mem::take(&mut f.meter_peak)))
    }
    // ------------------------=
    // FUNC: read_capture
    // DESC: Delivers an identifiable finite PCM recording and counts every hardware read.
    // ------------------=
    pub fn read_capture(_: execution::SecurityIdentity, out: &mut [i16]) -> usize {
        fixture(|f| { assert!(f.capture); assert!(valid_cap(f.capture_cap)); f.reads += 1;
            if ai::qwen::workers::clock_ns() <= f.opened_at { return 0; }
            if let Some(empty) = f.silence { out.fill(0); return if empty { 0 } else { out.len() }; }
            let count = out.len().min(speaker::SAMPLES.saturating_sub(f.pcm_at));
            for (index, value) in out[..count].iter_mut().enumerate() { *value = sample(f.pcm_at + index); }
            f.meter_peak = f.meter_peak.max(out[..count].iter().map(|v| v.unsigned_abs()).max().unwrap_or(0));
            f.pcm_at += count; count })
    }
}}
mod ai {
    pub use crate::voice_pcm;
    pub mod types { #[derive(Debug)] pub enum AiError { QueueFull, Denied } }
    pub mod voice { pub const RECOGNITION_DEADLINE_SECONDS: u64 = 60; }
    pub mod clock {
        pub struct Clock; pub static SYSTEM: Clock = Clock;
        impl Clock {
            // ------------------------=
            // FUNC: utc_nanoseconds
            // DESC: Provides diagnostic time without wall-clock dependencies.
            // ------------------=
            pub fn utc_nanoseconds(&self, now: u64) -> Option<u64> { Some(now) }
        }
    }
    pub mod qwen { pub mod workers {
        // ------------------------=
        // FUNC: clock_ns
        // DESC: Reads the explicitly advanced deterministic monotonic clock.
        // ------------------=
        pub fn clock_ns() -> u64 { crate::CLOCK.load(std::sync::atomic::Ordering::Relaxed) }
    }}
    pub mod voice_input {
        use crate::*;
        #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum InputState { Idle, Queued, Recognizing, Ready, Failed, Cancelled }
        pub struct Status { pub state: InputState, pub error: i32 }
        // ------------------------=
        // FUNC: status
        // DESC: Reports the controlled recognizer state without advancing it.
        // ------------------=
        pub fn status() -> Status { Status { state: fixture(|f| f.input), error: 0 } }
        // ------------------------=
        // FUNC: poll
        // DESC: Mirrors owner-specific capability expiry while keeping valid recognition delayed until explicitly released.
        // ------------------=
        pub fn poll() {
            let (state, owner, cap) = fixture(|f| (f.input, f.input_owner, f.input_cap));
            if matches!(state, InputState::Queued | InputState::Recognizing | InputState::Ready) && !valid_for(cap, owner) { stop(owner); }
        }
        // ------------------------=
        // FUNC: prepared
        // DESC: Makes native model warmup ready so tests target the capture handoff.
        // ------------------=
        pub fn prepared() -> bool { true }
        // ------------------------=
        // FUNC: prepare_failed
        // DESC: Keeps the independent warmup fault latch clear.
        // ------------------=
        pub fn prepare_failed() -> bool { false }
        // ------------------------=
        // FUNC: prepare
        // DESC: Models successful asynchronous preparation admission.
        // ------------------=
        pub fn prepare() -> bool { true }
        // ------------------------=
        // FUNC: recover_engine
        // DESC: Models successful recovery admission without modifying speech models.
        // ------------------=
        pub fn recover_engine() -> bool { true }
        // ------------------------=
        // FUNC: submit
        // DESC: Checks stop-before-ASR ordering and copies PCM under separate live recognition authority.
        // ------------------=
        pub fn submit(owner: execution::SecurityIdentity, cap: u64, pcm: &[i16]) -> Result<(), super::types::AiError> {
            assert_eq!(owner, OWNER); assert!(valid_cap(cap));
            fixture(|f| { assert!(!f.capture); assert_ne!(cap, f.capture_cap); assert!(!valid_cap(f.capture_cap));
                if f.queue_full { return Err(super::types::AiError::QueueFull); }
                assert!(matches!(f.input, InputState::Idle | InputState::Cancelled)); f.submitted = pcm.to_vec(); f.input_cap = cap; f.input_owner = owner; f.submit_ids.push(cap);
                f.input = InputState::Recognizing; f.events.push(Event::Submitted(cap)); Ok(()) })
        }
        // ------------------------=
        // FUNC: take
        // DESC: Models owner-safe delivery and expiry racing between the provider poll and transcript take.
        // ------------------=
        pub fn take(owner: execution::SecurityIdentity, out: &mut [u8]) -> Result<usize, super::types::AiError> {
            fixture(|f| {
                assert_eq!(f.input, InputState::Ready);
                if owner != f.input_owner { return Err(super::types::AiError::Denied); }
                if let Some(now) = f.expire_on_take.take() { CLOCK.store(now, std::sync::atomic::Ordering::Relaxed); }
                if !valid_for(f.input_cap, owner) || f.delivery_error {
                    f.input = InputState::Cancelled; f.transcript.fill(0); f.submitted.fill(0);
                    f.events.push(Event::Cancelled(f.input_cap)); return Err(super::types::AiError::Denied);
                }
                out[..f.transcript.len()].copy_from_slice(&f.transcript); f.transcript.fill(0); f.input = InputState::Idle;
                f.events.push(Event::Taken(f.input_cap)); Ok(f.transcript.len()) })
        }
        // ------------------------=
        // FUNC: stop
        // DESC: Clears only the requesting owner's recording and transcript, preserving a foreign ready result.
        // ------------------=
        pub fn stop(owner: execution::SecurityIdentity) -> bool {
            fixture(|f| {
                if owner != f.input_owner { return false; }
                f.events.push(Event::Cancelled(f.input_cap)); f.input = InputState::Cancelled;
                f.transcript.fill(0); f.submitted.fill(0); true
            })
        }
    }
}
mod native_compile_job {
    // ------------------------=
    // FUNC: platform
    // DESC: Supplies an available deterministic worker launch boundary.
    // ------------------=
    pub fn platform() -> Option<((), ())> { Some(((), ())) }
}
mod native_python_entropy {
    // ------------------------=
    // FUNC: next
    // DESC: Supplies synthetic entropy only for otherwise unreachable enrollment compilation.
    // ------------------=
    pub unsafe fn next(_: &[u8; 16]) -> Option<[u8; 32]> { Some([23; 32]) }
}
mod native_memory {
    pub struct Tables { pub bytes: Vec<u8> }
    // ------------------------=
    // FUNC: memory_mut
    // DESC: Replaces platform allocation with a unit-valued isolated worker boundary.
    // ------------------=
    pub fn memory_mut() {}
    // ------------------------=
    // FUNC: copy_to_user
    // DESC: Applies actual bounded copies into the mock worker's private byte buffer.
    // ------------------=
    pub fn copy_to_user(tables: &mut Tables, address: u64, bytes: &[u8]) -> Result<(), ()> {
        let end = (address as usize).checked_add(bytes.len()).ok_or(())?;
        tables.bytes.get_mut(address as usize..end).ok_or(())?.copy_from_slice(bytes); Ok(())
    }
    // ------------------------=
    // FUNC: copy_from_user
    // DESC: Applies actual bounded copies from the synthetic worker result buffer.
    // ------------------=
    pub fn copy_from_user(tables: &mut Tables, address: u64, out: &mut [u8]) -> Result<(), ()> {
        let end = (address as usize).checked_add(out.len()).ok_or(())?;
        out.copy_from_slice(tables.bytes.get(address as usize..end).ok_or(())?); Ok(())
    }
}
mod native_process { #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum State { Runnable, Exited(i64), Cancelled } }
mod native_app_task {
    use crate::*;
    pub struct Task;
    impl Task {
        // ------------------------=
        // FUNC: start_camera_worker
        // DESC: Records native worker admission without executing real inference or allocating its model heap.
        // ------------------=
        pub unsafe fn start_camera_worker(_: &[u8], owner: execution::SecurityIdentity, _: u32, _: (), _: (), _: u64, _: u32) -> Result<Self, ()> {
            assert_eq!(owner, OWNER); fixture(|f| { assert!(!f.capture); f.workers += 1; f.events.push(Event::Worker); }); Ok(Self)
        }
        // ------------------------=
        // FUNC: poll
        // DESC: Exercises the real coordinator PCM/result syscalls after an explicit deterministic worker completion.
        // ------------------=
        pub fn poll(&mut self, _: u64, authorized: bool, mut service: impl FnMut(execution::SecurityIdentity, &mut native_memory::Tables, u64, [u64; 6]) -> i64) -> native_process::State {
            if !authorized { return native_process::State::Cancelled; }
            if !fixture(|f| f.worker_complete) { return native_process::State::Runnable; }
            let mut tables = native_memory::Tables { bytes: vec![0; 65536] };
            let length = service(OWNER, &mut tables, 0x1280, [3, 0, 0, 0, 0, 0]);
            assert_eq!(length, (speaker::SAMPLES * 2) as i64);
            let mut pcm = Vec::new();
            for offset in (0..length as usize).step_by(65536) {
                let count = 65536.min(length as usize - offset);
                assert_eq!(service(OWNER, &mut tables, 0x1280, [3, offset as u64, 0, count as u64, 0, 0]), count as i64);
                pcm.extend_from_slice(&tables.bytes[..count]);
            }
            fixture(|f| f.worker_pcm = pcm);
            for (out, value) in tables.bytes[..1024].chunks_exact_mut(4).zip(embedding()) { out.copy_from_slice(&value.to_le_bytes()); }
            assert_eq!(service(OWNER, &mut tables, 0x1282, [0, 1024, 0, 0, 0, 0]), 1024);
            native_process::State::Exited(0)
        }
        // ------------------------=
        // FUNC: scrub_private
        // DESC: Confirms deterministic private worker erasure before production result publication.
        // ------------------=
        pub fn scrub_private(&mut self, offset: &mut usize) -> bool { *offset += 65536; true }
        // ------------------------=
        // FUNC: release
        // DESC: Completes injected worker reclamation after the production scrub sequence.
        // ------------------=
        pub fn release(self, _: ()) -> Result<(), ()> { Ok(()) }
    }
}
mod face_setup_host {
    // ------------------------=
    // FUNC: login_busy
    // DESC: Reports only the synthetic face job started by successful production voice proof.
    // ------------------=
    pub fn login_busy() -> bool { crate::fixture(|f| f.face_busy) }
    // ------------------------=
    // FUNC: start_login
    // DESC: Records face admission without manufacturing camera recognition.
    // ------------------=
    pub fn start_login(account: crate::identity::StableId) -> bool {
        assert_eq!(account, crate::ACCOUNT); crate::fixture(|f| { f.faces += 1; f.face_busy = true; f.events.push(crate::Event::Face); }); true
    }
    // ------------------------=
    // FUNC: login_caption
    // DESC: Supplies unused presentation copy for the production coordinator interface.
    // ------------------=
    pub fn login_caption() -> &'static [u8] { b"" }
}

// ------------------------=
// FUNC: main
// DESC: Registers the test-only coordinator binary with the repository behavior harness.
// ------------------=
fn main() {}
// ------------------------=
// FUNC: tick
// DESC: Advances monotonic time and one real coordinator poll with a selected account.
// ------------------=
fn tick(milliseconds: u64, selected: Option<identity::StableId>) {
    CLOCK.fetch_add(milliseconds * 1_000_000, std::sync::atomic::Ordering::Relaxed);
    voice_identity_host::poll(None, selected);
}
// ------------------------=
// FUNC: reset
// DESC: Cancels and drains previous test ownership before resetting injected boundaries.
// ------------------=
fn reset() {
    fixture(|f| { f.stop_ready = true; f.face_busy = false; }); voice_identity_host::cancel();
    for _ in 0..3 { tick(1, None); }
    *FIXTURE.get().unwrap().lock().unwrap() = Fixture::default();
    with_runtime(|r| { r.capabilities = capability::CapabilityManager::new(); r.identity.enabled = true; });
    CLOCK.store(1_000_000_000, std::sync::atomic::Ordering::Relaxed);
}
// ------------------------=
// FUNC: recorded
// DESC: Drives a real login from encrypted enrollment through complete private PCM with shutdown still pending.
// ------------------=
fn recorded() -> u64 {
    assert!(voice_identity_host::start_login(ACCOUNT));
    assert!(!voice_identity_host::accept_face(ACCOUNT, face_login::Proof::new(ACCOUNT, 1001)));
    for _ in 0..64 {
        tick(10, Some(ACCOUNT));
        if fixture(|f| f.pcm_at == speaker::SAMPLES) { break; }
    }
    assert_eq!(fixture(|f| f.pcm_at), speaker::SAMPLES);
    assert_eq!(voice_identity_host::login_feedback(), Some((login_voice_feedback::Stage::CheckingPhrase, 0)));
    fixture(|f| { assert!(f.submit_ids.is_empty()); assert_eq!(f.workers, 0); assert_eq!(f.faces, 0); f.capture_cap })
}
// ------------------------=
// FUNC: submitted
// DESC: Releases the pending physical stop and requires a distinct recognition capability on the real submission path.
// ------------------=
fn submitted() -> u64 {
    fixture(|f| f.stop_ready = true); tick(10, Some(ACCOUNT));
    let (capture, cap, pcm) = fixture(|f| (f.capture_cap, f.input_cap, f.submitted.clone()));
    assert_ne!(cap, capture); assert!(valid_cap(cap)); assert!(!valid_cap(capture));
    assert_eq!(pcm, (0..speaker::SAMPLES).map(sample).collect::<Vec<_>>()); cap
}

// ------------------------=
// FUNC: capture_handoff_preserves_pcm_and_orders_biometric_proof
// DESC: Exercises confirmed shutdown, delayed ASR, private PCM identity, worker delivery and voice-before-face proof.
// ------------------=
#[test]
fn capture_handoff_preserves_pcm_and_orders_biometric_proof() {
    let _serial = SERIAL.lock().unwrap(); reset(); let microphone = recorded();
    let counts = fixture(|f| (f.reads, f.renews));
    for _ in 0..3 { tick(500, Some(ACCOUNT)); }
    assert_eq!(fixture(|f| (f.reads, f.renews)), counts); assert!(valid_cap(microphone));
    let recognition = submitted();
    for _ in 0..20 { tick(500, Some(ACCOUNT)); assert!(valid_cap(recognition)); }
    assert_eq!(fixture(|f| (f.reads, f.renews)), counts);
    fixture(|f| { assert_eq!(f.workers, 0); assert_eq!(f.faces, 0); f.input = ai::voice_input::InputState::Ready; });
    tick(10, Some(ACCOUNT)); assert!(!valid_cap(recognition));
    fixture(|f| { assert_eq!(f.workers, 1); assert_eq!(f.faces, 0); f.worker_complete = true; });
    assert!(!voice_identity_host::accept_face(ACCOUNT, face_login::Proof::new(ACCOUNT, 1)));
    tick(10, Some(ACCOUNT)); assert!(!voice_identity_host::waiting_for_face());
    tick(10, Some(ACCOUNT)); assert!(voice_identity_host::waiting_for_face());
    let expected: Vec<u8> = (0..speaker::SAMPLES).flat_map(|i| sample(i).to_le_bytes()).collect();
    fixture(|f| {
        assert_eq!(f.worker_pcm, expected); assert_eq!(f.faces, 1);
        let stop = f.events.iter().position(|e| *e == Event::Stopped).unwrap();
        let submit = f.events.iter().position(|e| *e == Event::Submitted(recognition)).unwrap();
        let take = f.events.iter().position(|e| *e == Event::Taken(recognition)).unwrap();
        let worker = f.events.iter().position(|e| *e == Event::Worker).unwrap();
        let face = f.events.iter().position(|e| *e == Event::Face).unwrap();
        assert!(stop < submit && submit < take && take < worker && worker < face);
    });
    tick(10, Some(ACCOUNT));
    let now = ai::qwen::workers::clock_ns() / 1_000_000;
    assert!(voice_identity_host::accept_face(ACCOUNT, face_login::Proof::new(ACCOUNT, now)));
    assert!(voice_identity_host::take_proof().unwrap().consume(ACCOUNT, now));
    assert!(voice_identity_host::take_proof().is_none()); reset();
}

// ------------------------=
// FUNC: cancellation_account_change_and_recognition_failure_retire_authority
// DESC: Checks all terminal paths revoke saved-recording authority without starting voice or face inference.
// ------------------=
#[test]
fn cancellation_account_change_and_recognition_failure_retire_authority() {
    let _serial = SERIAL.lock().unwrap();
    for case in 0..4 {
        reset(); recorded(); let cap = submitted();
        match case {
            0 => voice_identity_host::cancel(),
            1 => tick(10, Some(OTHER)),
            2 => { fixture(|f| f.input = ai::voice_input::InputState::Failed); tick(10, Some(ACCOUNT)); },
            _ => { with_runtime(|r| r.identity.enabled = false); tick(10, Some(ACCOUNT)); },
        }
        assert!(!valid_cap(cap)); assert!(voice_identity_host::take_proof().is_none());
        fixture(|f| { assert_eq!(f.workers, 0); assert_eq!(f.faces, 0); assert!(!f.capture); assert!(f.events.contains(&Event::Cancelled(cap))); });
    }
    reset();
}

// ------------------------=
// FUNC: failed_stop_is_bounded_and_wrong_phrase_reopens_only_fresh_capture
// DESC: Prevents ASR while shutdown remains unconfirmed and verifies fresh capability/PCM after a rejected phrase.
// ------------------=
#[test]
fn failed_stop_is_bounded_and_wrong_phrase_reopens_only_fresh_capture() {
    let _serial = SERIAL.lock().unwrap(); reset(); let capture = recorded();
    let counts = fixture(|f| (f.reads, f.renews)); tick(2001, Some(ACCOUNT));
    assert!(!valid_cap(capture)); assert!(voice_identity_host::retryable_login());
    assert!(matches!(voice_identity_host::snapshot().0, ui::voice_setup_layout::Stage::Failed(_)));
    fixture(|f| { assert!(f.submit_ids.is_empty()); assert_eq!((f.reads, f.renews), counts); assert_eq!(f.faces, 0); });
    reset(); let old_capture = recorded(); let old_recognition = submitted();
    fixture(|f| { f.transcript = b"unrelated speech".to_vec(); f.input = ai::voice_input::InputState::Ready; });
    tick(10, Some(ACCOUNT)); assert!(!valid_cap(old_capture)); assert!(!valid_cap(old_recognition));
    let new_capture = fixture(|f| { assert_eq!(f.capture_ids.len(), 2); assert!(f.capture); assert_eq!(f.workers, 0); assert_eq!(f.faces, 0); f.capture_cap });
    assert_ne!(new_capture, old_capture); assert_ne!(new_capture, old_recognition); assert!(valid_cap(new_capture));
    assert_eq!(voice_identity_host::snapshot().0, ui::voice_setup_layout::Stage::Capturing);
    reset();
}

// ------------------------=
// FUNC: delivery_errors_fail_without_recapture_or_foreign_transcript_loss
// DESC: Covers expiry during take, explicit delivery failure, foreign ownership and normal poll expiry through the production coordinator.
// ------------------=
#[test]
fn delivery_errors_fail_without_recapture_or_foreign_transcript_loss() {
    let _serial = SERIAL.lock().unwrap();
    for case in 0..4 {
        reset(); recorded(); let recognition = submitted();
        let expiry = with_runtime(|r| r.capabilities.get(recognition).unwrap().expires_at.unwrap()).unwrap() * 1_000_000_000;
        let foreign_owner = execution::SecurityIdentity(OTHER.0);
        let foreign_cap = if case == 2 {
            with_runtime(|r| r.capabilities.grant(capability::CapabilityType::AudioInput, 0, 1, 0,
                foreign_owner, foreign_owner, Some(expiry / 1_000_000_000), 0).unwrap()).unwrap()
        } else { 0 };
        fixture(|f| {
            f.input = ai::voice_input::InputState::Ready;
            match case {
                0 => f.expire_on_take = Some(expiry),
                1 => f.delivery_error = true,
                2 => { f.input_owner = foreign_owner; f.input_cap = foreign_cap; f.transcript = vec![41, 42, 43, 44]; },
                _ => CLOCK.store(expiry, std::sync::atomic::Ordering::Relaxed),
            }
        });
        let foreign_pcm = fixture(|f| f.submitted.clone());
        tick(0, Some(ACCOUNT));
        assert!(!valid_cap(recognition)); assert!(voice_identity_host::retryable_login());
        assert_eq!(voice_identity_host::snapshot().0, ui::voice_setup_layout::Stage::Failed(ui::voice_setup_layout::Failure::Unavailable));
        assert!(voice_identity_host::take_proof().is_none());
        fixture(|f| {
            assert_eq!(f.capture_ids.len(), 1); assert!(!f.capture); assert_eq!(f.workers, 0); assert_eq!(f.faces, 0);
            if case == 2 {
                assert_eq!(f.input, ai::voice_input::InputState::Ready); assert_eq!(f.transcript, vec![41, 42, 43, 44]);
                assert_eq!(f.submitted, foreign_pcm); assert!(valid_for(foreign_cap, foreign_owner));
            } else {
                assert_eq!(f.input, ai::voice_input::InputState::Cancelled);
                assert!(f.transcript.iter().all(|&byte| byte == 0)); assert!(f.submitted.iter().all(|&sample| sample == 0));
            }
        });
    }
    reset();
}

// ------------------------=
// FUNC: quiet_login_keeps_one_stream_and_accepts_later_speech
// DESC: Exercises silent PCM and absent frames across two lease rotations before a fresh spoken login.
// ------------------=
#[test]
fn quiet_login_keeps_one_stream_and_accepts_later_speech() {
    let _serial = SERIAL.lock().unwrap();
    for empty in [true, false] {
        reset();
        fixture(|f| f.silence = Some(empty));
        assert!(voice_identity_host::start_login(ACCOUNT));
        for _ in 0..1_000 { tick(500, Some(ACCOUNT)); }
        assert_eq!(voice_identity_host::login_feedback(), Some((login_voice_feedback::Stage::Listening, 0)));
        fixture(|f| {
            assert_eq!(f.capture_ids.len(), 1);
            assert!(!valid_cap(f.capture_ids[0]));
            assert!(valid_cap(f.capture_cap));
            assert!(f.submit_ids.is_empty());
            f.silence = None;
        });
        for _ in 0..64 {
            tick(10, Some(ACCOUNT));
            if fixture(|f| f.pcm_at == speaker::SAMPLES) { break; }
        }
        submitted();
        tick(10, None);
        assert!(voice_identity_host::take_proof().is_none());
    }
    reset();
}

// ------------------------=
// FUNC: enrolled_login_waveform_follows_capture
// DESC: Passes quiet and voiced input through the enrolled login coordinator and checks its presentation envelope.
// ------------------=
#[test]
fn enrolled_login_waveform_follows_capture() {
    let _serial = SERIAL.lock().unwrap();
    reset();
    assert_eq!(voice_identity_host::login_display_peak(), None);
    fixture(|f| f.silence = Some(true));
    assert!(voice_identity_host::start_login(ACCOUNT));
    tick(10, Some(ACCOUNT));
    let stage = voice_identity_host::login_feedback().unwrap().0;
    assert_eq!(stage, login_voice_feedback::Stage::Listening);
    let quiet = login_voice_feedback::Frame::default()
        .advance(voice_identity_host::login_display_peak().map(|level| (stage, level)), 10, false);
    assert_eq!(quiet.level, 0);
    fixture(|f| f.silence = None);
    tick(10, Some(ACCOUNT));
    let speaking = quiet.advance(voice_identity_host::login_display_peak().map(|level| (stage, level)), 26, false);
    assert!(speaking.level > quiet.level);
    assert_eq!(voice_identity_host::login_display_peak(), Some(0));
    tick(10, None);
    assert_eq!(voice_identity_host::login_display_peak(), None);
    reset();
}
