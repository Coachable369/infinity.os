//! Fixed-membership image teams, isolated from the existing service cohort.
use super::*;

struct Team {
    task: unsafe extern "C" fn(*mut core::ffi::c_void, usize, usize),
    context: *mut core::ffi::c_void,
    count: usize,
    next: AtomicUsize,
}

// ------------------------=
// FUNC: invoke
// DESC: Gives each admitted participant one unique lane and the final team size before graph barriers can begin.
// ------------------=
unsafe extern "C" fn invoke(opaque: *mut core::ffi::c_void) {
    let team = unsafe { &*opaque.cast::<Team>() };
    let lane = team.next.fetch_add(1, Ordering::Relaxed);
    debug_assert!(lane < team.count);
    unsafe { (team.task)(team.context, lane, team.count); }
}

// ------------------------=
// FUNC: infinity_image_team
// DESC: Reserves only idle image-eligible APs before publishing a bounded team, then joins every participant before releasing its context.
// ------------------=
/// Safety: called by the image owner only. The callback must retire every lane,
/// including on cancellation, and may synchronize only these admitted lanes.
/// It must not allocate, dispatch nested work, or unwind across this boundary.
pub unsafe extern "C" fn infinity_image_team(
    task: unsafe extern "C" fn(*mut core::ffi::c_void, usize, usize),
    context: *mut core::ffi::c_void,
    requested: usize,
) -> usize {
    if !(1..=8).contains(&requested) { return 0; }
    let ready = image_admission::eligible(READY.load(Ordering::Acquire));
    let mut reserved = 0usize;
    for (index, slot) in SLOTS.iter().enumerate() {
        if reserved.count_ones() as usize == requested - 1 { break; }
        if ready & (1usize << index) != 0
            && slot.state.compare_exchange(0, RESERVED, Ordering::AcqRel, Ordering::Acquire).is_ok()
        { reserved |= 1usize << index; }
    }
    let count = reserved.count_ones() as usize + 1;
    let mut team = Team { task, context, count, next: AtomicUsize::new(0) };
    let job = PureJob {
        task: invoke,
        context: (&mut team as *mut Team).cast(),
        remaining: AtomicUsize::new(count - 1),
    };
    // Membership and remaining count are final before any helper sees the job.
    for (index, slot) in SLOTS.iter().enumerate() {
        if reserved & (1usize << index) == 0 { continue; }
        unsafe { (*slot.job.get()).pure = &job; }
        slot.state.store(PURE_MATH, Ordering::Release);
        #[cfg(not(target_os = "none"))]
        wake_host(index);
    }
    #[cfg(all(target_arch = "aarch64", target_os = "none"))]
    if reserved != 0 { unsafe { core::arch::asm!("sev", options(nomem, nostack)); } }
    unsafe { invoke(job.context); }
    while job.remaining.load(Ordering::Acquire) != 0 {
        #[cfg(not(target_os = "none"))]
        std::thread::yield_now();
        #[cfg(target_os = "none")]
        core::hint::spin_loop();
    }
    count
}
