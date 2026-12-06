//! Native SDXL-Lightning engine boundary. The owning service authorizes requests and persists results.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
pub const MAX_PROMPT: usize = 4096;
pub const STEPS: u8 = 4;
pub const MAX_DIMENSION: u32 = 1024;
pub const MIN_ARENA_BYTES: usize = 8 * 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Unavailable, Busy, InvalidPrompt, InvalidSize, OutOfMemory, Model, Deadline, Engine }

static BOOT_STATUS:AtomicU64=AtomicU64::new(0);
// ------------------------=
// FUNC: record_boot_status
// DESC: Retains the optional image loader's typed result without borrowing any speech resources.
// ------------------=
pub fn record_boot_status(status:u64) {BOOT_STATUS.store(status,Ordering::Release);}
// ------------------------=
// FUNC: unavailable_error
// DESC: Distinguishes missing payload, malformed payload and failed reserved-memory allocation.
// ------------------=
pub fn unavailable_error()->Error {match BOOT_STATUS.load(Ordering::Acquire) {
    3=>Error::OutOfMemory,2|4=>Error::Model,_=>Error::Unavailable,
}}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Idle, Queued, Loading, Encoding, Denoising, Decoding, Ready, Cancelled, Failed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub id: u64,
    pub stage: Stage,
    pub step: u8,
    pub total_steps: u8,
    pub peak_bytes: u64,
    pub error: Option<Error>,
}

#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub id: u64,
    pub prompt: &'a [u8],
    pub seed: u64,
    pub width: u32,
    pub height: u32,
    pub deadline_ns: u64,
}

pub struct Rgb<'a> { pub width: u32, pub height: u32, pub bytes: &'a [u8] }

static API_BORROWED: AtomicBool = AtomicBool::new(false);
// A nonzero id proves that no worker lease has ever accepted this prepared request.
static PENDING_ID: AtomicU64 = AtomicU64::new(0);
struct ApiBorrow;
impl ApiBorrow {
    // ------------------------=
    // FUNC: take
    // DESC: Prevents concurrent or reentrant mutation while a service callback borrows the immutable RGB result.
    // ------------------=
    fn take() -> Option<Self> {
        API_BORROWED.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).ok().map(|_| Self)
    }
}
impl Drop for ApiBorrow {
    // ------------------------=
    // FUNC: drop
    // DESC: Releases the short service-side borrow independently of native worker execution.
    // ------------------=
    fn drop(&mut self) { API_BORROWED.store(false, Ordering::Release); }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawSnapshot { id: u64, peak_bytes: u64, stage: u32, step: u32, error: u32, width: u32, height: u32 }

#[cfg(feature = "native-image")]
unsafe extern "C" {
    fn infinity_image_configure(model: *const u8, model_bytes: usize, arena: *mut u8,
        arena_bytes: usize, clock: extern "C" fn() -> u64) -> i32;
    fn infinity_image_parallel_configure(callback:unsafe extern "C" fn(unsafe extern "C" fn(*mut core::ffi::c_void),*mut core::ffi::c_void)->usize);
    fn infinity_image_available() -> i32;
    fn infinity_image_prepare(id: u64, prompt: *const u8, prompt_bytes: usize, seed: u64,
        width: u32, height: u32, deadline_ns: u64) -> i32;
    fn infinity_image_execute();
    fn infinity_image_snapshot(out: *mut RawSnapshot);
    fn infinity_image_cancel(id: u64) -> i32;
    fn infinity_image_release(id: u64) -> i32;
    fn infinity_image_poll_queued(id: u64) -> i32;
    fn infinity_image_rgb(id: u64, length: *mut usize) -> *const u8;
}

// ------------------------=
// FUNC: error
// DESC: Converts the versioned private engine status without exposing host errno or engine prose as authority.
// ------------------=
fn error(code: u32) -> Error {
    match code { 1 => Error::Unavailable, 2 => Error::Busy, 3 => Error::InvalidPrompt,
        4 => Error::InvalidSize, 5 => Error::OutOfMemory, 6 => Error::Model,
        7 => Error::Deadline, _ => Error::Engine }
}

// ------------------------=
// FUNC: configure
// DESC: Registers disjoint boot-owned resources once; the caller retains their exclusive lifetime until shutdown.
// ------------------=
/// Safety: Both resources must be boot-reserved and disjoint from every other engine and allocation;
/// the clock callback must be monotonic, worker-safe and free of service or UI locks.
/// The parallel callback must join all invocations before returning and never retain their context.
pub unsafe fn configure(model: &'static [u8], arena: &'static mut [u8],
    clock: extern "C" fn() -> u64,
    parallel:unsafe extern "C" fn(unsafe extern "C" fn(*mut core::ffi::c_void),*mut core::ffi::c_void)->usize) -> Result<(), Error> {
    if model.len() < 24 || &model[..4] != b"GGUF" { return Err(Error::Model); }
    if arena.len() < MIN_ARENA_BYTES || arena.as_ptr() as usize & 4095 != 0 {
        return Err(Error::OutOfMemory);
    }
    let model_start = model.as_ptr() as usize;
    let arena_start = arena.as_ptr() as usize;
    let model_end = model_start.checked_add(model.len()).ok_or(Error::Model)?;
    let arena_end = arena_start.checked_add(arena.len()).ok_or(Error::OutOfMemory)?;
    if model_start < arena_end && arena_start < model_end { return Err(Error::OutOfMemory); }
    #[cfg(feature = "native-image")]
    {
        unsafe {infinity_image_parallel_configure(parallel);}
        let code = unsafe { infinity_image_configure(model.as_ptr(), model.len(), arena.as_mut_ptr(), arena.len(), clock) };
        if code == 0 { Ok(()) } else { Err(error(code as u32)) }
    }
    #[cfg(not(feature = "native-image"))]
    { let _ = (clock,parallel); Err(Error::Unavailable) }
}

// ------------------------=
// FUNC: available
// DESC: Reports actual engine and boot-resource availability without claiming CPU admission or authorization.
// ------------------=
pub fn available() -> bool {
    #[cfg(feature = "native-image")]
    { unsafe { infinity_image_available() != 0 } }
    #[cfg(not(feature = "native-image"))]
    { false }
}

// ------------------------=
// FUNC: validate
// DESC: Bounds immutable input before native admission and forbids empty, invalid UTF-8 or embedded-NUL prompts.
// ------------------=
pub fn validate(request: Request<'_>) -> Result<(), Error> {
    if request.id == 0 || request.prompt.is_empty() || request.prompt.len() > MAX_PROMPT
        || request.prompt.contains(&0) || core::str::from_utf8(request.prompt).is_err()
        || request.prompt.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err(Error::InvalidPrompt);
    }
    if request.width < 256 || request.height < 256 || request.width > MAX_DIMENSION
        || request.height > MAX_DIMENSION || request.width % 64 != 0 || request.height % 64 != 0 {
        return Err(Error::InvalidSize);
    }
    if request.deadline_ns == 0 { return Err(Error::Deadline); }
    Ok(())
}

// ------------------------=
// FUNC: start
// DESC: Copies one admitted request and retains it privately when its dedicated worker is temporarily occupied.
// ------------------=
/// BSP/service-owner only. The spawn callback must invoke its entry at most once and return true
/// only after granting a worker lease which does not borrow reserved speech capacity.
pub fn start(request: Request<'_>, spawn: impl FnOnce(unsafe fn()) -> bool) -> Result<(), Error> {
    validate(request)?;
    let _borrow = ApiBorrow::take().ok_or(Error::Busy)?;
    #[cfg(feature = "native-image")]
    {
        let code = unsafe { infinity_image_prepare(request.id, request.prompt.as_ptr(), request.prompt.len(),
            request.seed, request.width, request.height, request.deadline_ns) };
        if code != 0 { return Err(error(code as u32)); }
        if !spawn(worker_entry) { PENDING_ID.store(request.id, Ordering::Release); }
        Ok(())
    }
    #[cfg(not(feature = "native-image"))]
    { let _ = spawn; Err(Error::Unavailable) }
}

// ------------------------=
// FUNC: worker_entry
// DESC: Executes the real CPU engine only on the caller's independently admitted image worker.
// ------------------=
pub unsafe fn worker_entry() {
    #[cfg(feature = "native-image")]
    unsafe { infinity_image_execute(); }
}

// ------------------------=
// FUNC: poll
// DESC: Reads atomic progress without performing inference, allocating memory or blocking the caller.
// ------------------=
pub fn poll() -> Snapshot {
    let mut raw = RawSnapshot::default();
    #[cfg(feature = "native-image")]
    unsafe { infinity_image_snapshot(&mut raw); }
    let stage = match raw.stage { 1 => Stage::Queued, 2 => Stage::Loading, 3 => Stage::Encoding,
        4 => Stage::Denoising, 5 => Stage::Decoding, 6 => Stage::Ready, 7 => Stage::Cancelled,
        8 => Stage::Failed, _ => Stage::Idle };
    Snapshot { id: raw.id, stage, step: raw.step.min(u32::from(STEPS)) as u8,
        total_steps: STEPS, peak_bytes: raw.peak_bytes,
        error: if raw.error == 0 { None } else { Some(error(raw.error)) } }
}

// ------------------------=
// FUNC: poll_admission
// DESC: Settles unleased cancellation or expiry and retries only the image worker at the native bounded cadence.
// ------------------=
/// BSP/service-owner only. The service must revalidate authority and cancel revoked requests first.
/// A successful spawn owns the request even while its worker has not entered the queued engine yet.
pub fn poll_admission(spawn: impl FnOnce(unsafe fn()) -> bool) -> Snapshot {
    #[cfg(feature = "native-image")]
    if let Some(_borrow) = ApiBorrow::take() {
        let id = PENDING_ID.load(Ordering::Acquire);
        if id != 0 {
            let result = unsafe { infinity_image_poll_queued(id) };
            if result == 2 || (result == 1 && spawn(worker_entry)) {
                PENDING_ID.store(0, Ordering::Release);
            }
        }
    }
    #[cfg(not(feature = "native-image"))]
    let _ = spawn;
    poll()
}

// ------------------------=
// FUNC: cancel
// DESC: Requests cancellation for the exact correlation while the worker retains all resources until quiescent.
// ------------------=
pub fn cancel(id: u64) -> bool {
    #[cfg(feature = "native-image")]
    { unsafe { infinity_image_cancel(id) != 0 } }
    #[cfg(not(feature = "native-image"))]
    { let _ = id; false }
}

// ------------------------=
// FUNC: release
// DESC: Scrubs the bounded completed output and retires only a quiescent matching request.
// ------------------=
pub fn release(id: u64) -> bool {
    let Some(_borrow) = ApiBorrow::take() else { return false; };
    #[cfg(feature = "native-image")]
    { unsafe { infinity_image_release(id) != 0 } }
    #[cfg(not(feature = "native-image"))]
    { let _ = id; false }
}

// ------------------------=
// FUNC: with_rgb
// DESC: Borrows a checked complete RGB image only until the service callback returns, before explicit release.
// ------------------=
/// BSP/service-owner only; the callback must not release or replace the backend request.
pub fn with_rgb<R>(id: u64, callback: impl FnOnce(Rgb<'_>) -> R) -> Option<R> {
    let _borrow = ApiBorrow::take()?;
    #[cfg(feature = "native-image")]
    {
        let mut raw = RawSnapshot::default();
        unsafe { infinity_image_snapshot(&mut raw); }
        if raw.id != id || raw.stage != 6 || raw.width > MAX_DIMENSION || raw.height > MAX_DIMENSION {
            return None;
        }
        let expected = (raw.width as usize).checked_mul(raw.height as usize)?.checked_mul(3)?;
        let mut length = 0;
        let bytes = unsafe { infinity_image_rgb(id, &mut length) };
        if bytes.is_null() || length != expected || length == 0 { return None; }
        Some(callback(Rgb { width: raw.width, height: raw.height,
            bytes: unsafe { core::slice::from_raw_parts(bytes, length) } }))
    }
    #[cfg(not(feature = "native-image"))]
    { let _ = (id, callback); None }
}
