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

// ------------------------=
// FUNC: convolution_preserves_state_and_scalar_equations
// DESC: Checks every channel against scalar convolution/SiLU, unaligned weights, zero-state isolation and exact slice write bounds.
// ------------------=
#[test]
fn convolution_preserves_state_and_scalar_equations() {
    let count=257;
    let old:Vec<f32>=(0..count*3).map(|i|((i*13%79)as f32-39.0)/11.0).collect();
    let input:Vec<f32>=(0..count).map(|i|((i*17%61)as f32-30.0)/7.0).collect();
    let weights:Vec<f32>=(0..count*4).map(|i|((i*19%47)as f32-23.0)/19.0).collect();
    let mut bytes=vec![0x55];bytes.extend(weights.iter().flat_map(|f|f.to_le_bytes()));
    let tensor=Tensor{name:b"conv",kind:0,rank:2,dimensions:[4,count,0,0],data:&bytes[1..]};
    for zero in [false,true] {
        let source=if zero{vec![f32::NAN;count*3]}else{old.clone()};
        let mut next=vec![999.0;count*3];let mut output=vec![999.0;count];
        math::convolution(&source,&mut next,&input,&mut output,tensor,5,133,zero);
        for c in 0..count {
            if !(5..133).contains(&c){assert_eq!(output[c],999.0);assert_eq!(&next[c*3..c*3+3],&[999.0;3]);continue;}
            let past=if zero{[0.0;3]}else{[old[c*3],old[c*3+1],old[c*3+2]]};
            let mut sum=0.0;for j in 0..3{sum+=past[j]*weights[c*4+j];}sum+=input[c]*weights[c*4+3];
            close(output[c],math::silu(sum)as f64,0.000002);
            assert_eq!(&next[c*3..c*3+3],&[past[1],past[2],input[c]]);
        }
    }
}

// ------------------------=
// FUNC: residual_matches_scalar_and_preserves_slice_boundaries
// DESC: Verifies exact F32 sums across the native maximum width and untouched neighboring elements.
// ------------------=
#[test]
fn residual_matches_scalar_and_preserves_slice_boundaries() {
    let mut target: Vec<f32> = (0..5122).map(|i| (i as f32 - 2000.0) / 17.0).collect();
    let source: Vec<f32> = (0..5120).map(|i| (i as f32 - 3000.0) / 13.0).collect();
    let mut expected = target.clone();
    for i in 0..5120 { expected[i + 1] += source[i]; }
    math::residual(&mut target[1..5121], &source);
    assert_eq!(target, expected);
    math::residual(&mut [], &[]);
}

// ------------------------=
// FUNC: bf16_projection_matches_ordered_dots_and_bounds
// DESC: Exercises unaligned BF16 data, tail widths, row offsets, exact ordered sums and invalid geometry rejection.
// ------------------=
#[test]
fn bf16_projection_matches_ordered_dots_and_bounds() {
    for width in [1, 7, 128, 5120] {
        let rows = 9;
        let mut bytes = vec![0u8; 1 + width * rows * 2];
        for i in 0..width * rows {
            let word = (((i as f32 - 3072.0) / 100.0).to_bits() >> 16) as u16;
            bytes[1+i*2..3+i*2].copy_from_slice(&word.to_le_bytes());
        }
        let tensor = Tensor { name: b"bf16", kind: 30, rank: 2, dimensions: [width,rows,1,1], data: &bytes[1..] };
        let input: Vec<f32> = (0..width).map(|i| (i as f32 - 129.0) / 37.0).collect();
        let mut output = [12345.0; 10];
        math::bf16_rows(tensor, &input, 1, &mut output[1..9]).unwrap();
        for row in 1..9 {
            let weights: Vec<f32> = (0..width).map(|i| {
                let at = 1 + (row * width + i)*2;
                f32::from_bits((u16::from_le_bytes([bytes[at],bytes[at+1]]) as u32)<<16)
            }).collect();
            assert_eq!(output[row].to_bits(), math::dot(&weights,&input).to_bits());
        }
        assert_eq!((output[0],output[9]),(12345.0,12345.0));
        assert_eq!(math::bf16_rows(tensor,&input,9,&mut output[..1]),Err(Error::Format));
    }
}

// ------------------------=
// FUNC: delta_tail_preserves_ordered_products
// DESC: Checks partial recurrence rows and four-lane accumulation tails against unfused ordered dot operations.
// ------------------=
#[test]
fn delta_tail_preserves_ordered_products() {
    for width in [1, 4, 7, 8, 12, 127, 128] {
        let old: Vec<f32> = (0..width*width).map(|i| (i as f32 - 250.0) / 29.0).collect();
        let q: Vec<f32> = (0..width).map(|i| (i as f32 - 35.0) / 41.0).collect();
        let k: Vec<f32> = (0..width).map(|i| (i as f32 - 80.0) / 37.0).collect();
        let v: Vec<f32> = (0..width).map(|i| (i as f32 - 99.0) / 53.0).collect();
        let mut expected = old.clone(); let mut wanted = vec![0.0; width];
        for row in 0..width {
            let state = &mut expected[row*width..(row+1)*width];
            for x in state.iter_mut() { *x *= 0.75; }
            let delta = (v[row] - math::dot(state,&k)) * 0.375;
            for i in 0..width { state[i] += delta * k[i]; }
            wanted[row] = math::dot(state,&q) * (1.0 / (width as f32).sqrt());
        }
        let mut actual = vec![0.0; width*width]; let mut output = vec![0.0; width];
        for first in (0..width).step_by(8) {
            math::delta_rows(&old,&mut actual,&q,&k,&v,&mut output,0.75,0.375,first,false);
        }
        assert_eq!(actual,expected); assert_eq!(output,wanted);
    }
}

// ------------------------=
// FUNC: ordered_dot_matches_four_scalar_lanes_with_unaligned_vectors
// DESC: Checks exact product/sum order at partial and full attention widths with only four-byte arena alignment.
// ------------------=
#[test]
fn ordered_dot_matches_four_scalar_lanes_with_unaligned_vectors() {
    for count in [1, 7, 128, 256, 17408] {
        let a: Vec<f32> = (0..count+1).map(|i| (i as f32 - 567.0) / 43.0).collect();
        let b: Vec<f32> = (0..count+2).map(|i| (i as f32 - 345.0) / 37.0).collect();
        let a=&a[1..]; let b=&b[2..];
        let mut lanes=[-0.0f64;4]; let mut i=0;
        while i+4<=count {
            for lane in 0..4 { let product=a[i+lane]*b[i+lane]; lanes[lane]+=product as f64; }
            i+=4;
        }
        let mut total=(lanes[0]+lanes[1])+(lanes[2]+lanes[3]);
        while i<count { let product=a[i]*b[i]; total+=product as f64; i+=1; }
        assert_eq!(math::dot(a,b).to_bits(),(total as f32).to_bits());
    }
}

// ------------------------=
// FUNC: attention_values_preserve_time_order_and_slice_boundaries
// DESC: Checks each native value lane against separate scalar multiply/adds across two time slices and unaligned buffers.
// ------------------=
#[test]
fn attention_values_preserve_time_order_and_slice_boundaries() {
    let stride=512; let count=39;
    let values: Vec<f32>=(0..count*stride+1).map(|i| ((i*37%211) as f32-103.0)/41.0).collect();
    let scores: Vec<f32>=(0..count).map(|i| (i as f32-20.0)/17.0).collect();
    let mut actual=vec![12.0;258];let mut expected=actual.clone();
    for t in 0..count {for i in 0..256 {let product=scores[t]*values[1+t*stride+i];expected[1+i]+=product;}}
    math::values(&values[1..],&scores[..32],stride,&mut actual[1..257]);
    math::values(&values[1+32*stride..],&scores[32..],stride,&mut actual[1..257]);
    assert_eq!(actual,expected);
    math::values(&[],&[],stride,&mut actual[1..257]);
    assert_eq!(actual,expected);
}

// ------------------------=
// FUNC: batched_prefill_matches_independent_packed_rows
// DESC: Checks distinct three-token activations, odd row counts, unaligned weights, maximum widths, row-major outputs and bounded writes against each scalar packed reference.
// ------------------=
#[test]
fn batched_prefill_matches_independent_packed_rows() {
    for width in [256, 5120, 17408] {
        let rows = 7;
        let stride = width / 128 * 34;
        let mut allocation = vec![0u8; 1 + rows * stride];
        let bytes = &mut allocation[1..];
        for (i, block) in bytes.chunks_exact_mut(34).enumerate() {
            block[..2].copy_from_slice(&[0x3555u16, 0xbc00, 0x4200][i % 3].to_le_bytes());
            for (j, byte) in block[2..].iter_mut().enumerate() { *byte = (i * 37 + j * 13) as u8; }
        }
        let token_stride = width / 256 + width / 4;
        let mut packed = vec![0.; 3 * token_stride];
        for token in 0..3 {
            let (scales, values) = packed[token * token_stride..(token + 1) * token_stride].split_at_mut(width / 256);
            for (i, scale) in scales.iter_mut().enumerate() { *scale = (token + 1) as f32 * (i % 3 + 1) as f32 / 128.; }
            for (i, value) in values.iter_mut().enumerate() { *value = f32::from_bits((i as u32).wrapping_mul(0x9173abcd).wrapping_add(token as u32 * 7123)); }
        }
        let mut planar = packed.clone();
        for token in 0..3 {
            let values = &mut planar[token * token_stride + width / 256..(token + 1) * token_stride];
            for first in (0..width / 256).step_by(4) { simd::planarize_q8(values, width, first, (first + 4).min(width / 256)).unwrap(); }
        }
        let tensor = Tensor { name: b"batch", kind: 142, rank: 2, dimensions: [width, rows, 1, 1], data: bytes };
        let mut output = vec![12345.; 3 * rows + 2];
        simd::batch_rows(tensor, &planar, 1, &mut output[1..1 + 3 * (rows - 1)]).unwrap();
        assert_eq!(output[0], 12345.);
        assert!(output[1 + 3 * (rows - 1)..].iter().all(|v| *v == 12345.));
        for row in 1..rows {
            for token in 0..3 {
                let (scales, values) = packed[token * token_stride..(token + 1) * token_stride].split_at(width / 256);
                let expected = simd::packed_scalar(&bytes[row * stride..(row + 1) * stride], values, scales);
                assert_eq!(output[1 + (row - 1) * 3 + token], expected);
            }
        }
        assert_eq!(simd::batch_rows(tensor, &planar[..planar.len() - 1], 0, &mut output[1..4]), Err(Error::Format));
    }
}

// ------------------------=
// FUNC: batched_projection_timing_preserves_outputs
// DESC: Reports matched native packed-kernel costs for three independent activations while asserting every output against the production single-token kernel.
// ------------------=
#[test]
fn batched_projection_timing_preserves_outputs() {
    use std::{hint::black_box, time::Instant};
    let width = 17408;
    let rows = 8;
    let stride = width / 128 * 34;
    let mut bytes = vec![0u8; rows * stride];
    for (i, block) in bytes.chunks_exact_mut(34).enumerate() {
        block[..2].copy_from_slice(&0x3c00u16.to_le_bytes());
        for (j, byte) in block[2..].iter_mut().enumerate() { *byte = (i * 37 + j * 13) as u8; }
    }
    let packed_stride = width / 256 + width / 4;
    let mut packed = vec![0.; 3 * packed_stride];
    for token in 0..3 {
        let (scales, values) = packed[token * packed_stride..(token + 1) * packed_stride].split_at_mut(width / 256);
        scales.fill((token + 1) as f32 / 128.);
        for (i, value) in values.iter_mut().enumerate() { *value = f32::from_bits((i as u32).wrapping_mul(0x9173abcd).wrapping_add(token as u32 * 7123)); }
    }
    let mut planar = packed.clone();
    for token in 0..3 {
        let values = &mut planar[token * packed_stride + width / 256..(token + 1) * packed_stride];
        for first in (0..width / 256).step_by(4) { simd::planarize_q8(values, width, first, (first + 4).min(width / 256)).unwrap(); }
    }
    let tensor = Tensor { name: b"bench", kind: 142, rank: 2, dimensions: [width, rows, 1, 1], data: &bytes };
    let mut single = [0.; 24]; let mut batch = [0.; 24];
    let start = Instant::now();
    for _ in 0..1000 {
        for token in 0..3 {
            let (scales, values) = packed[token * packed_stride..(token + 1) * packed_stride].split_at(width / 256);
            simd::packed_rows(tensor, values, scales, 0, black_box(&mut single[token * rows..(token + 1) * rows])).unwrap();
        }
    }
    let sequential = start.elapsed().as_nanos();
    let start = Instant::now();
    for _ in 0..1000 { simd::batch_rows(tensor, &planar, 0, black_box(&mut batch)).unwrap(); }
    let batched = start.elapsed().as_nanos();
    for row in 0..rows { for token in 0..3 { assert_eq!(single[token * rows + row], batch[row * 3 + token]); } }
    eprintln!("batch_kernel_sequential_ns={sequential} batch_kernel_batched_ns={batched}");
}

// ------------------------=
// FUNC: planar_worker_preserves_all_row_tails_and_bias_extremes
// DESC: Compares refreshed and reused planar worker output to scalar packed dots for odd rows, four-byte caches, extreme activations and byte-aligned weights.
// ------------------=
#[test]
fn planar_worker_preserves_all_row_tails_and_bias_extremes() {
    for width in [256, 5120, 17408] {
        let stride = width / 128 * 34;
        for rows in [1, 2, 3, 4, 5, 31, 32] {
            let mut weights = vec![0u8; rows * stride + 1];
            for (i, block) in weights[1..].chunks_exact_mut(34).enumerate() {
                block[..2].copy_from_slice(&[0x3555u16, 0xbc00, 0x0001, 0x4200][i % 4].to_le_bytes());
                for (j, byte) in block[2..].iter_mut().enumerate() { *byte = (i * 17 + j * 53) as u8; }
            }
            let mut input:Vec<f32>=(0..width).map(|i| match i / 128 % 4 {
                0 => 127.0, 1 => -127.0, 2 => 0.0, _ => (i as i32 % 255 - 127) as f32,
            }).collect();
            let mut packed=vec![0.0;width/4];let mut scales=vec![0.0;width/256];let mut cursor=0;
            while !simd::prepare_q8(&input,&mut packed,&mut scales,&mut cursor).unwrap() {}
            let expected:Vec<f32>=(0..rows).map(|r|simd::packed_scalar(&weights[1+r*stride..1+(r+1)*stride],&packed,&scales)).collect();
            let mut output=vec![12345.0;rows+2];let mut cache=vec![98765.0;simd::CACHE_FLOATS+2];
            unsafe { worker_rows(weights.as_ptr().add(1),input.as_ptr(),width,rows,
                output.as_mut_ptr().add(1),cache.as_mut_ptr().add(1),true); }
            assert_eq!(output[1..=rows].iter().map(|v|v.to_bits()).collect::<Vec<_>>(),expected.iter().map(|v|v.to_bits()).collect::<Vec<_>>());
            input.fill(f32::NAN);
            unsafe { worker_rows(weights.as_ptr().add(1),input.as_ptr(),width,rows,
                output.as_mut_ptr().add(1),cache.as_mut_ptr().add(1),false); }
            assert_eq!(&output[1..=rows],expected.as_slice());
            assert_eq!(output[0],12345.0);assert_eq!(output[rows+1],12345.0);
            assert_eq!(cache[0],98765.0);assert_eq!(cache[simd::CACHE_FLOATS+1],98765.0);
        }
    }
}

// ------------------------=
// FUNC: decoder_cursor_resolves_noncontiguous_blocks
// DESC: Checks exact tensor bytes through cached block cursors even when descriptors are interleaved, and rejects invalid origins and missing blocks.
// ------------------=
#[test]
fn decoder_cursor_resolves_noncontiguous_blocks() {
    let mut bytes=Vec::from(*b"GGUF");
    bytes.extend_from_slice(&3u32.to_le_bytes());
    bytes.extend_from_slice(&3u64.to_le_bytes());
    bytes.extend_from_slice(&0u64.to_le_bytes());
    for (index,name) in [b"blk.2.b".as_slice(),b"blk.1.a",b"blk.2.a"].iter().enumerate() {
        bytes.extend_from_slice(&(name.len() as u64).to_le_bytes());bytes.extend_from_slice(name);
        bytes.extend_from_slice(&1u32.to_le_bytes());bytes.extend_from_slice(&1u64.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());bytes.extend_from_slice(&(index as u64*32).to_le_bytes());
    }
    bytes.resize((bytes.len()+31)&!31,0);
    for value in [3.0f32,5.0,7.0] {bytes.extend_from_slice(&value.to_le_bytes());bytes.extend_from_slice(&[0;28]);}
    let model=Model::parse(&bytes).unwrap();
    let start=model.prefix_cursor(b"blk.2.").unwrap();
    for (name,value) in [(b"blk.2.b",3.0f32),(b"blk.2.a",7.0)] {
        let tensor=model.tensor_from(start,name).unwrap();
        assert_eq!(tensor.data,value.to_le_bytes());
        assert_eq!(tensor.data,model.tensor(name).unwrap().data);
    }
    assert!(model.tensor_from(0,b"blk.2.a").is_err());
    assert!(model.tensor_from(usize::MAX,b"blk.2.a").is_err());
    assert!(model.prefix_cursor(b"blk.3.").is_err());
    assert!(matches!(model.tensor_from(start,b"blk.2.missing"),Err(Error::Missing)));
}

#[test]
// ------------------------=
// FUNC: recurrent_head_groups_match_rows_and_keep_neighbors
// DESC: Compares grouped recurrence with the bounded scalar-row API and verifies unclaimed state/output remain untouched.
// ------------------=
fn recurrent_head_groups_match_rows_and_keep_neighbors() {
    let old:Vec<f32>=(0..48*16384).map(|i|(i%71) as f32/91.0).collect();
    let conv:Vec<f32>=(0..10240).map(|i|(i%13) as f32/73.0).collect();
    let decay=vec![0.75;48];let beta=vec![0.375;48];
    for zero in [false,true] {
        let mut expected=vec![-123.0;old.len()];let mut actual=expected.clone();
        let mut aout=vec![-234.0;6144];let mut eout=aout.clone();
        for h in 6..12 {let qk=(h%16)*128;
            for row in (0..128).step_by(8) {math::delta_rows(&old[h*16384..(h+1)*16384],&mut expected[h*16384..(h+1)*16384],
                &conv[qk..qk+128],&conv[2048+qk..2048+qk+128],&conv[4096+h*128..4096+(h+1)*128],
                &mut eout[h*128..(h+1)*128],decay[h],beta[h],row,zero);}
        }
        math::delta_heads(&old,&mut actual,&conv,&mut aout,&decay,&beta,6,12,zero);
        assert_eq!(actual,expected);assert_eq!(aout,eout);
    }
}

#[test]
// ------------------------=
// FUNC: finite_simd_detects_every_nonfinite_lane_and_slice_tail
// DESC: Verifies signed zero, subnormals, largest finite values and every exceptional lane across SIMD and chunk boundaries with four-byte alignment.
// ------------------=
fn finite_simd_detects_every_nonfinite_lane_and_slice_tail() {
    for length in [0,1,3,4,15,16,17,16383,16384,16385] {
        let mut data=vec![f32::MAX;length+1];
        if length>0 {data[1]=f32::from_bits(1);data[length]=-0.0;}
        assert!(math::finite(&data[1..]).is_ok());
        for index in (0..length).filter(|i|*i<32||*i+2>=length) {
            for bits in [0x7f800000,0xff800000,0x7fc00001,0xff800001] {
                let old=data[index+1];data[index+1]=f32::from_bits(bits);
                assert!(math::finite(&data[1..]).is_err());data[index+1]=old;
            }
        }
    }
}
