mod image_team_contract {
    use super::*;
    use core::sync::atomic::AtomicPtr;
    struct Fixture {
        requested: usize,
        expected: usize,
        visits: [AtomicUsize; 8],
        active: AtomicUsize,
        arrived: AtomicUsize,
        returned: AtomicUsize,
        release: AtomicBool,
        cancel: AtomicBool,
        bad: AtomicBool,
        done: AtomicBool,
    }
    static CONTEXT: AtomicPtr<Fixture> = AtomicPtr::new(core::ptr::null_mut());
    // ------------------------=
    // FUNC: lane
    // DESC: Exercises a barrier using only the final admitted team, with cooperative cancellation and no abandoned readers.
    // ------------------=
    unsafe extern "C" fn lane(opaque: *mut core::ffi::c_void, index: usize, count: usize) {
        let state = unsafe { &*opaque.cast::<Fixture>() };
        if count != state.expected || index >= count || index >= 8 {
            state.bad.store(true, Ordering::Release); return;
        }
        state.active.fetch_add(1, Ordering::AcqRel);
        state.visits[index].fetch_add(1, Ordering::Relaxed);
        state.arrived.fetch_add(1, Ordering::Release);
        let start = std::time::Instant::now();
        while state.arrived.load(Ordering::Acquire) < count
            || (!state.release.load(Ordering::Acquire) && !state.cancel.load(Ordering::Acquire))
        {
            if start.elapsed().as_secs() >= 5 { state.bad.store(true, Ordering::Release); break; }
            std::thread::yield_now();
        }
        state.active.fetch_sub(1, Ordering::Release);
    }
    // ------------------------=
    // FUNC: owner
    // DESC: Calls the production team admission API from a real image-owned AP.
    // ------------------=
    unsafe fn owner() {
        let state = CONTEXT.load(Ordering::Acquire);
        let count = unsafe { infinity_image_team(lane, state.cast(), (*state).requested) };
        unsafe {
            (*state).returned.store(count, Ordering::Release);
            (*state).done.store(true, Ordering::Release);
        }
    }
    // ------------------------=
    // FUNC: fixed_membership_survives_partial_capacity_and_cancellation
    // DESC: Verifies one-to-six real participants, requested limits, unique lanes, reserved services and joined cancellation before mailbox reuse.
    // ------------------=
    #[test]
    fn fixed_membership_survives_partial_capacity_and_cancellation() {
        let _lock = TEST_LOCK.lock().unwrap();
        for (cpus, requested, expected) in [(7,8,1), (9,8,3), (12,8,6), (12,2,2)] {
            let threads = start_fixture_workers(cpus);
            for cancel in [false, true] {
                let mut state = Box::new(Fixture {
                    requested, expected, visits: core::array::from_fn(|_| AtomicUsize::new(0)),
                    active: AtomicUsize::new(0), arrived: AtomicUsize::new(0),
                    returned: AtomicUsize::new(0), release: AtomicBool::new(false),
                    cancel: AtomicBool::new(false), bad: AtomicBool::new(false), done: AtomicBool::new(false),
                });
                CONTEXT.store(&mut *state, Ordering::Release);
                assert!(unsafe { background_image(owner) });
                await_condition(|| state.arrived.load(Ordering::Acquire) == expected);
                assert!(SLOTS[..6].iter().all(|slot| slot.state.load(Ordering::Acquire) == 0));
                QUEUED_BACKGROUND_RAN.store(false, Ordering::Release);
                assert!(unsafe { background_speech(queued_background) });
                await_condition(|| QUEUED_BACKGROUND_RAN.load(Ordering::Acquire));
                if cancel { state.cancel.store(true, Ordering::Release); }
                else { state.release.store(true, Ordering::Release); }
                await_condition(|| state.done.load(Ordering::Acquire));
                assert_eq!(state.returned.load(Ordering::Acquire), expected);
                assert_eq!(state.active.load(Ordering::Acquire), 0);
                assert!(!state.bad.load(Ordering::Acquire));
                for (index, visits) in state.visits.iter().enumerate() {
                    assert_eq!(visits.load(Ordering::Acquire), usize::from(index < expected));
                }
                await_condition(|| SLOTS[..cpus].iter().all(|slot| slot.state.load(Ordering::Acquire) == 0));
            }
            finish_fixture_workers(threads);
        }
        // Invalid team sizes must not dereference the intentionally null context.
        for requested in [0, 9, usize::MAX] {
            assert_eq!(unsafe { infinity_image_team(lane, core::ptr::null_mut(), requested) }, 0);
        }
    }
}
