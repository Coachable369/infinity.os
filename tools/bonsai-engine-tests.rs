//! Focused numerical tests included inside the native Bonsai module; no model download or full inference.
use super::*;

// ------------------------=
// FUNC: close
// DESC: Compares numerical values with explicit finite and relative/absolute bounds.
// ------------------=
fn close(actual: f32, expected: f64, tolerance: f64) {
    assert!(actual.is_finite());
    assert!(
        (actual as f64 - expected).abs() <= tolerance * (1.0 + expected.abs()),
        "actual={actual} expected={expected}"
    );
}

// ------------------------=
// FUNC: hadamard_signs_and_inverse_match_dense_sylvester
// DESC: Compares every output against an independently constructed Walsh matrix and checks inverse sign order.
// ------------------=
#[test]
fn hadamard_signs_and_inverse_match_dense_sylvester() {
    let input: Vec<f32> = (0..2048)
        .map(|i| ((i * 17 % 67) as f32 - 33.0) / 64.0)
        .collect();
    let signs: Vec<i32> = (0..2048).map(|i| if i % 3 == 1 { -1 } else { 1 }).collect();
    let bytes: Vec<u8> = signs.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut actual = vec![0.0; input.len()];
    math::transform(&input, &mut actual, &bytes, false);
    for block in 0..2 {
        for row in 0..1024usize {
            let mut expected = 0.0f64;
            for col in 0..1024usize {
                let coefficient = if (row & col).count_ones() % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                expected += coefficient
                    * input[block * 1024 + col] as f64
                    * signs[block * 1024 + col] as f64
                    / 32.0;
            }
            assert_eq!(actual[block * 1024 + row] as f64, expected);
        }
    }
    math::unrotate_embedding(&mut actual, &bytes);
    assert_eq!(actual, input);
}

// ------------------------=
// FUNC: grouped_gdn_projection_preserves_all_head_lanes
// DESC: Checks tiled-to-grouped head order independently after undoing only the Hadamard transform.
// ------------------=
#[test]
fn grouped_gdn_projection_preserves_all_head_lanes() {
    let input: Vec<f32> = (0..6144).map(|i| i as f32 / 128.0).collect();
    let signs: Vec<u8> = (0..6144).flat_map(|_| 1i32.to_le_bytes()).collect();
    let mut actual = vec![0.0; 6144];
    math::transform(&input, &mut actual, &signs, true);
    math::hadamard(&mut actual);
    for key in 0..16 {
        for repeat in 0..3 {
            for lane in 0..128 {
                assert_eq!(
                    actual[(key * 3 + repeat) * 128 + lane],
                    input[(repeat * 16 + key) * 128 + lane]
                );
            }
        }
    }
}

// ------------------------=
// FUNC: normalization_and_gates_obey_pinned_equations
// DESC: Checks epsilon-clamped L2, learned RMS, in-place parity, and raw recurrent gate activation.
// ------------------=
#[test]
fn normalization_and_gates_obey_pinned_equations() {
    let mut zero = [0.0; 4];
    math::l2(&mut zero);
    assert_eq!(zero, [0.0; 4]);
    let mut tiny = [3e-8, 4e-8, 0.0, 0.0];
    math::l2(&mut tiny);
    close(tiny[0], 0.03, 1e-7);
    close(tiny[1], 0.04, 1e-7);
    let mut unit = [3.0, 4.0];
    math::l2(&mut unit);
    close(unit[0], 0.6, 1e-7);
    close(unit[1], 0.8, 1e-7);
    let input = [3.0f32, 4.0, 0.0, -12.0];
    let weights = [2.0f32, 0.5, -1.0, 3.0];
    let bytes: Vec<u8> = weights.iter().flat_map(|w| w.to_le_bytes()).collect();
    let tensor = Tensor {
        name: b"norm",
        dimensions: [4, 1, 1, 1],
        rank: 1,
        kind: 0,
        data: &bytes,
    };
    let mut output = [0.0; 4];
    math::rms(&input, &mut output, tensor);
    let divisor = (169.0f64 / 4.0 + 1e-6).sqrt();
    for i in 0..4 {
        close(
            output[i],
            input[i] as f64 / divisor * weights[i] as f64,
            2e-7,
        );
    }
    let mut in_place = input;
    math::rms_in_place(&mut in_place, tensor);
    assert_eq!(output, in_place);
    close(math::decay(0.0, 0.0, -1.0), 0.5, 1e-7);
    close(math::decay(21.0, 0.0, -0.5), (-10.5f64).exp(), 1e-7);
    assert_eq!(math::sigmoid(0.0), 0.5);
    assert_eq!(math::silu(0.0), 0.0);
    assert_eq!(math::finite(&[f32::INFINITY]), Err(Error::Format));
}

// ------------------------=
// FUNC: recurrent_delta_matches_dense_state_and_respects_row_bound
// DESC: Compares three recurrent transitions against a differently laid-out F64 state oracle and checks immutable input.
// ------------------=
#[test]
fn recurrent_delta_matches_dense_state_and_respects_row_bound() {
    const N: usize = 16;
    let mut oracle = [[0.0f64; N]; N]; // [key][value], unlike production's transposed storage.
    let mut old = vec![f32::NAN; N * N];
    for token in 0..3 {
        let q: Vec<f32> = (0..N).map(|i| (i as f32 - 7.0) / 32.0).collect();
        let k: Vec<f32> = (0..N)
            .map(|i| ((i * 3 + token) % 11) as f32 / 32.0)
            .collect();
        let v: Vec<f32> = (0..N)
            .map(|i| (i as f32 + token as f32 - 5.0) / 16.0)
            .collect();
        let decay = [0.75f32, 0.5, 0.9][token];
        let beta = 0.375f32;
        let mut next_oracle = [[0.0f64; N]; N];
        let mut expected_output = [0.0f64; N];
        for j in 0..N {
            let predicted: f64 = (0..N)
                .map(|i| oracle[i][j] * decay as f64 * k[i] as f64)
                .sum();
            let delta = (v[j] as f64 - predicted) * beta as f64;
            for i in 0..N {
                next_oracle[i][j] = oracle[i][j] * decay as f64 + k[i] as f64 * delta;
                expected_output[j] += next_oracle[i][j] * q[i] as f64 / (N as f64).sqrt();
            }
        }
        let original_bits: Vec<u32> = old.iter().map(|x| x.to_bits()).collect();
        let mut new = vec![12345.0; N * N];
        let mut output = vec![12345.0; N];
        math::delta_rows(
            &old,
            &mut new,
            &q,
            &k,
            &v,
            &mut output,
            decay,
            beta,
            0,
            token == 0,
        );
        assert!(new[8 * N..].iter().all(|x| *x == 12345.0));
        assert!(output[8..].iter().all(|x| *x == 12345.0));
        math::delta_rows(
            &old,
            &mut new,
            &q,
            &k,
            &v,
            &mut output,
            decay,
            beta,
            8,
            token == 0,
        );
        assert_eq!(
            old.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            original_bits
        );
        for j in 0..N {
            close(output[j], expected_output[j], 2e-7);
            for i in 0..N {
                close(new[j * N + i], next_oracle[i][j], 2e-7);
            }
        }
        oracle = next_oracle;
        old = new;
    }
}

// ------------------------=
// FUNC: q8_preparation_is_bounded_and_rounds_ties_even
// DESC: Checks signed-max scale, midpoint rounding, zero blocks, bounded writes and rejection of nonfinite input.
// ------------------=
#[test]
fn q8_preparation_is_bounded_and_rounds_ties_even() {
    let mut input = vec![0.0; 1536];
    input[..8].copy_from_slice(&[127.0, 0.5, 1.5, 2.5, -0.5, -1.5, -2.5, -127.0]);
    let mut packed = vec![f32::from_bits(0x12345678); input.len() / 4];
    let mut scales = vec![12345.0; 6];
    let mut cursor = 0;
    assert!(!simd::prepare_q8(&input, &mut packed, &mut scales, &mut cursor).unwrap());
    assert_eq!(cursor, 4);
    assert_eq!(&scales[4..], &[12345.0; 2]);
    assert!(packed[256..].iter().all(|x| x.to_bits() == 0x12345678));
    assert!(simd::prepare_q8(&input, &mut packed, &mut scales, &mut cursor).unwrap());
    assert_eq!(cursor, 6);
    assert_eq!(scales[0], -1.0);
    let actual: Vec<i8> = packed[..2]
        .iter()
        .flat_map(|x| x.to_bits().to_le_bytes().map(|b| b as i8))
        .collect();
    assert_eq!(actual, [-127, 0, -2, -2, 0, 2, 2, 127]);
    assert!(scales[1..].iter().all(|x| *x == 0.0));
    input[0] = f32::NAN;
    assert_eq!(
        simd::prepare_q8(&input, &mut packed, &mut scales, &mut 0),
        Err(Error::Format)
    );
    assert_eq!(
        simd::prepare_q8(&input[..128], &mut packed, &mut scales, &mut 0),
        Err(Error::Format)
    );
}

// ------------------------=
// FUNC: packed_q8_matches_expanded_weights_and_worker_cache_reuse
// DESC: Exercises actual NEON when available, all packed codes, unaligned rows, cache refresh and exact write boundaries.
// ------------------=
#[test]
fn packed_q8_matches_expanded_weights_and_worker_cache_reuse() {
    for width in [256, 5120, 17408] {
        let stride = width / 128 * 34;
        let mut storage = vec![0u8; stride * 10 + 1];
        for (i, block) in storage[1..].chunks_exact_mut(34).enumerate() {
            block[..2].copy_from_slice(&[0x3555u16, 0xbc00, 0x4200, 0x0001][i % 4].to_le_bytes());
            for (j, byte) in block[2..].iter_mut().enumerate() {
                *byte = (i * 32 + j) as u8;
            }
        }
        let mut input: Vec<f32> = (0..width)
            .map(|i| ((i * 67 % 101) as f32 - 50.0) / 32.0)
            .collect();
        let mut packed = vec![0.0; width / 4];
        let mut scales = vec![0.0; width / 256];
        let mut cursor = 0;
        while !simd::prepare_q8(&input, &mut packed, &mut scales, &mut cursor).unwrap() {}
        let tensor = Tensor {
            name: b"pq2",
            dimensions: [width, 10, 1, 1],
            rank: 2,
            kind: 142,
            data: &storage[1..],
        };
        let mut guarded = vec![98765.0; 10];
        simd::packed_rows(tensor, &packed, &scales, 1, &mut guarded[1..9]).unwrap();
        assert_eq!(guarded[0], 98765.0);
        assert_eq!(guarded[9], 98765.0);
        let mut expanded = vec![0.0; width];
        for row in 1..9 {
            quant::row(tensor, row, &mut expanded).unwrap();
            let mut expected = 0.0f64;
            for i in 0..width {
                let q = ((packed[i / 4].to_bits() >> (8 * (i % 4))) as u8) as i8;
                expected += expanded[i] as f64 * q as f64 * scales[i / 256] as f64;
            }
            close(guarded[row], expected, 2e-5);
            let scalar = simd::packed_scalar(
                &tensor.data[row * stride..(row + 1) * stride],
                &packed,
                &scales,
            );
            assert_eq!(guarded[row].to_bits(), scalar.to_bits());
        }
        let mut cache = vec![0.0; simd::CACHE_FLOATS + 2];
        cache[0] = 999.0;
        cache[simd::CACHE_FLOATS + 1] = 999.0;
        let mut output = [0.0; 8];
        unsafe {
            worker_rows(
                tensor.data.as_ptr().add(stride),
                input.as_ptr(),
                width,
                8,
                output.as_mut_ptr(),
                cache.as_mut_ptr().add(1),
                true,
            );
        }
        assert_eq!(&output, &guarded[1..9]);
        input.fill(f32::NAN);
        unsafe {
            worker_rows(
                tensor.data.as_ptr().add(stride),
                input.as_ptr(),
                width,
                8,
                output.as_mut_ptr(),
                cache.as_mut_ptr().add(1),
                false,
            );
        }
        assert_eq!(&output, &guarded[1..9]);
        unsafe {
            worker_rows(
                tensor.data.as_ptr().add(stride),
                input.as_ptr(),
                width,
                8,
                output.as_mut_ptr(),
                cache.as_mut_ptr().add(1),
                true,
            );
        }
        assert!(output.iter().all(|x| x.is_nan()));
        assert_eq!(cache[0], 999.0);
        assert_eq!(cache[simd::CACHE_FLOATS + 1], 999.0);
    }
}
