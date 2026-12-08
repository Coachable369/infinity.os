// Standalone-worker-compatible PQ2 queue behavior; no Bonsai, GGUF, libm, or audio dependencies.
mod bonsai_queue {
    use super::*;

    static HOLD: AtomicBool = AtomicBool::new(false);
    static RELEASE: AtomicBool = AtomicBool::new(false);
    static STARTED: AtomicUsize = AtomicUsize::new(0);
    static ACTIVE: AtomicUsize = AtomicUsize::new(0);
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static REFRESHES: AtomicUsize = AtomicUsize::new(0);
    static BAD_STATE: AtomicBool = AtomicBool::new(false);
    static MAX_CHUNK: AtomicUsize = AtomicUsize::new(0);

    struct Cohort {
        threads: Vec<std::thread::JoinHandle<()>>,
    }
    impl Cohort {
        // ------------------------=
        // FUNC: new
        // DESC: Starts an isolated host mailbox cohort under the existing worker-test mutex.
        // ------------------=
        fn new() -> Self {
            HOLD.store(false, Ordering::Release);
            RELEASE.store(false, Ordering::Release);
            STARTED.store(0, Ordering::Release);
            ACTIVE.store(0, Ordering::Release);
            CALLS.store(0, Ordering::Release);
            REFRESHES.store(0, Ordering::Release);
            BAD_STATE.store(false, Ordering::Release);
            MAX_CHUNK.store(0, Ordering::Release);
            Self {
                threads: start_fixture_workers(6),
            }
        }
    }
    impl Drop for Cohort {
        // ------------------------=
        // FUNC: drop
        // DESC: Releases held callbacks and retires readers before test-owned matrix buffers can be dropped.
        // ------------------=
        fn drop(&mut self) {
            RELEASE.store(true, Ordering::Release);
            discard();
            drain();
            finish_fixture_workers(core::mem::take(&mut self.threads));
        }
    }

    // ------------------------=
    // FUNC: toy_rows
    // DESC: Reads encoded row IDs and copied activations while observing real chunk bounds and per-worker cache refresh.
    // ------------------=
    unsafe fn toy_rows(
        data: *const u8,
        input: *const f32,
        width: usize,
        rows: usize,
        output: *mut f32,
        cache: *mut f32,
        refresh: bool,
    ) {
        ACTIVE.fetch_add(1, Ordering::AcqRel);
        if cache != (&raw mut BONSAI_ASSIST_CACHE).cast::<f32>() {
            STARTED.fetch_add(1, Ordering::Release);
        }
        CALLS.fetch_add(1, Ordering::Relaxed);
        MAX_CHUNK.fetch_max(rows, Ordering::Relaxed);
        // Only AP callbacks are deliberately held; BSP work retains its bounded-return contract.
        while cache != (&raw mut BONSAI_ASSIST_CACHE).cast::<f32>() && HOLD.load(Ordering::Acquire) && !RELEASE.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        if width == 0 || width > BONSAI_WIDTH || width % 256 != 0 || rows > BONSAI_CHUNK_ROWS {
            BAD_STATE.store(true, Ordering::Release);
        }
        if refresh {
            REFRESHES.fetch_add(1, Ordering::Relaxed);
            unsafe {
                *cache = *input + *input.add(width - 1);
                *cache.add(CACHE_FLOATS - 1) = 31415.0;
            }
        } else if unsafe { *cache.add(CACHE_FLOATS - 1) } != 31415.0 {
            BAD_STATE.store(true, Ordering::Release);
        }
        let stride = width / 128 * 34;
        for row in 0..rows {
            let id = u32::from_le(unsafe {
                core::ptr::read_unaligned(data.add(row * stride).cast::<u32>())
            });
            unsafe {
                *output.add(row) = id as f32 + *cache;
            }
        }
        ACTIVE.fetch_sub(1, Ordering::Release);
    }

    // ------------------------=
    // FUNC: row_ids
    // DESC: Builds valid-sized packed storage whose toy codec identifies row offsets independently of queue state.
    // ------------------=
    fn row_ids(width: usize, count: usize, first: u32) -> Vec<u8> {
        let stride = width / 128 * 34;
        let mut bytes = vec![0u8; stride * count];
        for (i, row) in bytes.chunks_exact_mut(stride).enumerate() {
            row[..4].copy_from_slice(&(first + i as u32).to_le_bytes());
        }
        bytes
    }

    // ------------------------=
    // FUNC: toy_batch_rows
    // DESC: Checks packed mailbox ownership and three-output row layout through the real worker scheduler.
    // ------------------=
    unsafe fn toy_batch_rows(data: *const u8, input: *const f32, width: usize,
        rows: usize, output: *mut f32, cache: *mut f32, _refresh: bool) {
        ACTIVE.fetch_add(1, Ordering::AcqRel);
        if cache != (&raw mut BONSAI_ASSIST_CACHE).cast::<f32>() {
            STARTED.fetch_add(1, Ordering::Release);
        }
        CALLS.fetch_add(1, Ordering::Relaxed);
        MAX_CHUNK.fetch_max(rows * 3, Ordering::Relaxed);
        // Only AP callbacks are deliberately held; BSP work retains its bounded-return contract.
        while cache != (&raw mut BONSAI_ASSIST_CACHE).cast::<f32>() && HOLD.load(Ordering::Acquire) && !RELEASE.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        if width == 0 || width > BONSAI_WIDTH || width % 256 != 0 || rows > 8 {
            BAD_STATE.store(true, Ordering::Release);
        }
        let stride = width / 128 * 34;
        let packed_stride = width / 256 + width / 4;
        for row in 0..rows {
            let id = u32::from_le(core::ptr::read_unaligned(data.add(row * stride).cast::<u32>()));
            for token in 0..3 {
                *output.add(row * 3 + token) = id as f32 + *input.add(token * packed_stride)
                    + *input.add((token + 1) * packed_stride - 1);
            }
        }
        ACTIVE.fetch_sub(1, Ordering::Release);
    }

    // ------------------------=
    // FUNC: pq2_batch_copies_three_activations_and_bounds_row_writes
    // DESC: Exercises wide packed inputs, partial row starts, tail chunks, ownership copies and malformed shape rejection.
    // ------------------=
    #[test]
    fn pq2_batch_copies_three_activations_and_bounds_row_writes() {
        let _lock = TEST_LOCK.lock().unwrap();
        let width = BONSAI_WIDTH;
        let rows = 73;
        let packed_stride = width / 256 + width / 4;
        let data = row_ids(width, rows, 100);
        let mut input = vec![0.0; 3 * packed_stride];
        for token in 0..3 {
            input[token * packed_stride] = 10.0 * token as f32;
            input[(token + 1) * packed_stride - 1] = 0.5;
        }
        let mut output = vec![-999.0; rows * 3 + 2];
        let _cohort = Cohort::new();
        HOLD.store(true, Ordering::Release);
        let mut cursor = 17 * 3;
        assert_eq!(unsafe { bonsai_batch_rows(&data, &input, width,
            &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) }, Some(false));
        await_condition(|| STARTED.load(Ordering::Acquire) > 0);
        input.fill(1000.0);
        RELEASE.store(true, Ordering::Release);
        await_condition(|| unsafe { bonsai_batch_rows(&data, &input, width,
            &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) } == Some(true));
        assert_eq!(cursor, 0);
        assert!(output[..1 + 17 * 3].iter().all(|v| *v == -999.0));
        assert_eq!(*output.last().unwrap(), -999.0);
        for row in 17..rows {
            for token in 0..3 {
                assert_eq!(output[1 + row * 3 + token], 100.5 + row as f32 + token as f32 * 10.0);
            }
        }
        assert!(MAX_CHUNK.load(Ordering::Acquire) <= 24);
        assert!(!BAD_STATE.load(Ordering::Acquire));
        let calls = CALLS.load(Ordering::Acquire);
        for bad_width in [0, 255, BONSAI_WIDTH + 256] {
            assert_eq!(unsafe { bonsai_batch_rows(&data, &input, bad_width,
                &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) }, None);
        }
        assert_eq!(unsafe { bonsai_batch_rows(&data, &input[..input.len() - 1], width,
            &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) }, None);
        assert_eq!(unsafe { bonsai_batch_rows(&data[..data.len() - 1], &input, width,
            &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) }, None);
        assert_eq!(unsafe { bonsai_batch_rows(&data, &input, width,
            &mut output[1..rows * 3], &mut cursor, toy_batch_rows) }, None);
        cursor = 1;
        assert_eq!(unsafe { bonsai_batch_rows(&data, &input, width,
            &mut output[1..rows * 3 + 1], &mut cursor, toy_batch_rows) }, None);
        assert_eq!(CALLS.load(Ordering::Acquire), calls);
        assert_eq!(unsafe { PENDING.0 }, 0);
    }

    // ------------------------=
    // FUNC: pq2_batch_cancellation_preserves_single_token_replacement
    // DESC: Abandons an active batch and verifies that the next ordinary projection cannot observe stale batch results.
    // ------------------=
    #[test]
    fn pq2_batch_cancellation_preserves_single_token_replacement() {
        let _lock = TEST_LOCK.lock().unwrap();
        let old_data = row_ids(256, 97, 10000);
        let packed = vec![2.0; 3 * (256 / 256 + 256 / 4)];
        let mut abandoned = vec![-1.0; 97 * 3];
        let data = row_ids(256, 49, 200);
        let input = vec![3.0; 256];
        let mut output = vec![-2.0; 49];
        let _cohort = Cohort::new();
        HOLD.store(true, Ordering::Release);
        let mut cursor = 0;
        assert_eq!(unsafe { bonsai_batch_rows(&old_data, &packed, 256,
            &mut abandoned, &mut cursor, toy_batch_rows) }, Some(false));
        await_condition(|| STARTED.load(Ordering::Acquire) > 0);
        discard();
        assert_eq!(unsafe { bonsai_rows(&data, &input, &mut output, &mut cursor, toy_rows) }, Some(false));
        assert!(output.iter().all(|v| *v == -2.0));
        RELEASE.store(true, Ordering::Release);
        await_condition(|| unsafe { bonsai_rows(&data, &input, &mut output, &mut cursor, toy_rows) } == Some(true));
        assert!(abandoned.iter().all(|v| *v == -1.0));
        for (row, value) in output.iter().enumerate() { assert_eq!(*value, 206.0 + row as f32); }
        assert!(!BAD_STATE.load(Ordering::Acquire));
        assert_eq!(ACTIVE.load(Ordering::Acquire), 0);
        assert_eq!(unsafe { PENDING.0 }, 0);
    }

    // ------------------------=
    // FUNC: pq2_cancelled_matrix_cannot_publish_into_replacement
    // DESC: Cancels actual in-flight callbacks, changes both matrix dimensions, and verifies stale-result isolation.
    // ------------------=
    #[test]
    fn pq2_cancelled_matrix_cannot_publish_into_replacement() {
        let _lock = TEST_LOCK.lock().unwrap();
        // Buffers precede the cohort so panic cleanup retires every AP before releasing model bytes.
        let old_data = row_ids(256, 4097, 10000);
        let old_input = vec![1.0; 256];
        let mut abandoned = vec![-12345.0; 4099];
        let new_data = row_ids(BONSAI_WIDTH, CHUNK_ROWS * 7 + 3, 20000);
        let mut new_input = vec![0.0; BONSAI_WIDTH];
        new_input[0] = 2.0;
        new_input[BONSAI_WIDTH - 1] = 4.0;
        let mut replacement = vec![-67890.0; CHUNK_ROWS * 7 + 5];
        let _cohort = Cohort::new();
        HOLD.store(true, Ordering::Release);
        let mut cursor = 0;
        assert_eq!(
            unsafe {
                bonsai_rows(
                    &old_data,
                    &old_input,
                    &mut abandoned[1..4098],
                    &mut cursor,
                    toy_rows,
                )
            },
            Some(false)
        );
        await_condition(|| STARTED.load(Ordering::Acquire) > 0);
        assert!(ACTIVE.load(Ordering::Acquire) > 0);
        discard();
        assert_eq!(
            unsafe {
                bonsai_rows(
                    &new_data,
                    &new_input,
                    &mut replacement[1..CHUNK_ROWS * 7 + 4],
                    &mut cursor,
                    toy_rows,
                )
            },
            Some(false)
        );
        assert!(replacement.iter().all(|x| *x == -67890.0));
        RELEASE.store(true, Ordering::Release);
        await_condition(|| unsafe { bonsai_rows(&new_data, &new_input,
            &mut replacement[1..CHUNK_ROWS * 7 + 4], &mut cursor, toy_rows) } == Some(true));
        assert_eq!(cursor, 0);
        assert!(abandoned.iter().all(|x| *x == -12345.0));
        assert_eq!(replacement[0], -67890.0);
        assert_eq!(*replacement.last().unwrap(), -67890.0);
        for (i, &value) in replacement[1..CHUNK_ROWS * 7 + 4].iter().enumerate() {
            assert_eq!(value, 20000.0 + i as f32 + 6.0);
        }
        assert!(!BAD_STATE.load(Ordering::Acquire));
        assert!(MAX_CHUNK.load(Ordering::Acquire) <= BONSAI_CHUNK_ROWS);
        assert_eq!(ACTIVE.load(Ordering::Acquire), 0);
        assert_eq!(unsafe { PENDING.0 }, 0);
    }

    // ------------------------=
    // FUNC: pq2_full_vocabulary_copies_input_and_rejects_oversized_shapes
    // DESC: Accepts all 248320 vocabulary rows and partial starts, then rejects oversized matrices with sufficient backing storage.
    // ------------------=
    #[test]
    fn pq2_full_vocabulary_copies_input_and_rejects_oversized_shapes() {
        let _lock = TEST_LOCK.lock().unwrap();
        const OVERSIZED: usize = 348 * 1024;
        let data = row_ids(256, OVERSIZED, 0);
        let mut input = vec![0.0; 256];
        input[0] = 1.25;
        input[255] = 2.75;
        let mut output = vec![-98765.0; OVERSIZED + 2];
        let too_wide_input = vec![0.0; BONSAI_WIDTH + 256];
        let too_wide_data = row_ids(BONSAI_WIDTH + 256, 1, 0);
        let _cohort = Cohort::new();
        HOLD.store(true, Ordering::Release);
        let mut cursor = 17;
        assert_eq!(
            unsafe {
                bonsai_rows(
                    &data,
                    &input,
                    &mut output[1..BONSAI_ROWS + 1],
                    &mut cursor,
                    toy_rows,
                )
            },
            Some(false)
        );
        await_condition(|| STARTED.load(Ordering::Acquire) > 0);
        // APs must read their dispatch-time copies, even when every callback is held before reading input.
        input.fill(1000.0);
        RELEASE.store(true, Ordering::Release);
        await_condition(|| unsafe { bonsai_rows(&data, &input,
            &mut output[1..BONSAI_ROWS + 1], &mut cursor, toy_rows) } == Some(true));
        assert_eq!(cursor, 0);
        assert!(output[..18].iter().all(|v| *v == -98765.0));
        for row in 17..BONSAI_ROWS {
            assert_eq!(output[row + 1], row as f32 + 4.0);
        }
        assert!(output[BONSAI_ROWS + 1..].iter().all(|v| *v == -98765.0));
        assert!(CALLS.load(Ordering::Acquire) > REFRESHES.load(Ordering::Acquire));
        assert!((1..=6).contains(&REFRESHES.load(Ordering::Acquire)));
        assert!(!BAD_STATE.load(Ordering::Acquire));
        let calls = CALLS.load(Ordering::Acquire);
        for count in [BONSAI_ROWS + 1, OVERSIZED] {
            assert_eq!(
                unsafe {
                    bonsai_rows(
                        &data,
                        &input,
                        &mut output[1..count + 1],
                        &mut cursor,
                        toy_rows,
                    )
                },
                None
            );
        }
        assert_eq!(
            unsafe {
                bonsai_rows(
                    &too_wide_data,
                    &too_wide_input,
                    &mut output[1..2],
                    &mut cursor,
                    toy_rows,
                )
            },
            None
        );
        assert_eq!(
            unsafe {
                bonsai_rows(
                    &data[..67],
                    &input,
                    &mut output[1..2],
                    &mut cursor,
                    toy_rows,
                )
            },
            None
        );
        assert_eq!(CALLS.load(Ordering::Acquire), calls);
        assert_eq!(unsafe { PENDING.0 }, 0);
        assert!(SLOTS
            .iter()
            .all(|slot| slot.state.load(Ordering::Acquire) == 0));
        assert_eq!(output[0], -98765.0);
        assert_eq!(*output.last().unwrap(), -98765.0);
    }
}
