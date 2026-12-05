//! Active test-only scalar numerical oracle for Bonsai native hardware adapters.
use super::{Error, Tensor};

// ------------------------=
// FUNC: scalar
// DESC: Reads a validated, unaligned little-endian F32 parameter.
// ------------------=
pub(super) fn scalar(t: Tensor<'_>, i: usize) -> f32 {
    let at = i * 4;
    f32::from_le_bytes(t.data[at..at + 4].try_into().unwrap())
}

// ------------------------=
// FUNC: dot
// DESC: Accumulates F32 products in F64 as the upstream scalar dot reference does.
// ------------------=
pub(super) fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (*a * *b) as f64).sum::<f64>() as f32
}

// ------------------------=
// FUNC: rms
// DESC: Applies learned RMS normalization using the pinned epsilon and F64 sum.
// ------------------=
pub(super) fn rms(input: &[f32], output: &mut [f32], w: Tensor<'_>) {
    let mean = (input.iter().map(|x| (x * x) as f64).sum::<f64>() / input.len() as f64) as f32;
    let scale = 1.0 / libm::sqrtf(mean + 1e-6);
    for (i, (x, y)) in input.iter().zip(output).enumerate() {
        *y = (*x * scale) * scalar(w, i);
    }
}

// ------------------------=
// FUNC: rms_in_place
// DESC: Normalizes one attention or recurrent head without an intermediate allocation.
// ------------------=
pub(super) fn rms_in_place(x: &mut [f32], w: Tensor<'_>) {
    let mean = (x.iter().map(|v| (v * v) as f64).sum::<f64>() / x.len() as f64) as f32;
    let scale = 1.0 / libm::sqrtf(mean + 1e-6);
    for (i, v) in x.iter_mut().enumerate() {
        *v = (*v * scale) * scalar(w, i);
    }
}

// ------------------------=
// FUNC: l2
// DESC: Implements Prism L2 normalization with max(sqrt(sum), epsilon), not RMS.
// ------------------=
pub(super) fn l2(x: &mut [f32]) {
    let sum = x.iter().map(|v| (v * v) as f64).sum::<f64>() as f32;
    let scale = 1.0 / libm::sqrtf(sum).max(1e-6);
    for v in x {
        *v *= scale;
    }
}

// ------------------------=
// FUNC: sigmoid
// DESC: Computes the scalar sigmoid gate used by attention and GDN beta.
// ------------------=
pub(super) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + libm::expf(-x))
}

// ------------------------=
// FUNC: silu
// DESC: Computes the graph's SiLU activation without host math services.
// ------------------=
pub(super) fn silu(x: f32) -> f32 {
    x * sigmoid(x)
}

// ------------------------=
// FUNC: decay
// DESC: Applies the pre-exponentiated negative A weight and pinned softplus threshold.
// ------------------=
pub(super) fn decay(alpha: f32, bias: f32, a: f32) -> f32 {
    let x = alpha + bias;
    libm::expf(
        a * if x > 20.0 {
            x
        } else {
            libm::logf(1.0 + libm::expf(x))
        },
    )
}

// ------------------------=
// FUNC: hadamard
// DESC: Applies the normalized 1024-wide Sylvester transform independently to each block.
// ------------------=
pub(super) fn hadamard(x: &mut [f32]) {
    debug_assert_eq!(x.len() % 1024, 0);
    for block in x.chunks_exact_mut(1024) {
        let mut stride = 1;
        while stride < 1024 {
            for base in (0..1024).step_by(stride * 2) {
                for j in 0..stride {
                    let (a, b) = (block[base + j], block[base + j + stride]);
                    block[base + j] = a + b;
                    block[base + j + stride] = a - b;
                }
            }
            stride *= 2;
        }
        for v in block {
            *v *= 1.0 / 32.0;
        }
    }
}

// ------------------------=
// FUNC: grouped_source
// DESC: Maps grouped GDN output coordinates back to the tiled 16-key-head source order.
// ------------------=
pub(super) fn grouped_source(i: usize) -> usize {
    let head = i / 128;
    ((head % 3) * 16 + head / 3) * 128 + i % 128
}

// ------------------------=
// FUNC: transform
// DESC: Permutes optional GDN heads, applies explicit signs, then rotates matmul input.
// ------------------=
pub(super) fn transform(input: &[f32], output: &mut [f32], signs: &[u8], grouped: bool) {
    for (i, v) in output.iter_mut().enumerate() {
        let sign = i32::from_le_bytes(signs[i * 4..i * 4 + 4].try_into().unwrap());
        *v = input[if grouped { grouped_source(i) } else { i }] * sign as f32;
    }
    hadamard(output);
}

// ------------------------=
// FUNC: unrotate_embedding
// DESC: Restores a latent embedding using signs after, rather than before, Hadamard.
// ------------------=
pub(super) fn unrotate_embedding(x: &mut [f32], signs: &[u8]) {
    hadamard(x);
    for (i, v) in x.iter_mut().enumerate() {
        *v *= i32::from_le_bytes(signs[i * 4..i * 4 + 4].try_into().unwrap()) as f32;
    }
}

// ------------------------=
// FUNC: rope
// DESC: Rotates the first 64 dimensions in split-half order for equal text MRoPE positions.
// ------------------=
pub(super) fn rope(x: &mut [f32], angles: &[(f32, f32); 32]) {
    for (i, &(s, c)) in angles.iter().enumerate() {
        let (a, b) = (x[i], x[i + 32]);
        x[i] = a * c - b * s;
        x[i + 32] = a * s + b * c;
    }
}

// ------------------------=
// FUNC: delta_rows
// DESC: Writes eight transposed recurrent state rows and their outputs from immutable prior state.
// ------------------=
pub(super) fn delta_rows(
    old: &[f32],
    new: &mut [f32],
    q: &[f32],
    k: &[f32],
    v: &[f32],
    output: &mut [f32],
    decay: f32,
    beta: f32,
    first: usize,
    zero: bool,
) {
    let width = q.len();
    let scale = 1.0 / libm::sqrtf(width as f32);
    for j in first..(first + 8).min(width) {
        let row = &mut new[j * width..(j + 1) * width];
        for i in 0..width {
            row[i] = if zero {
                0.0
            } else {
                old[j * width + i] * decay
            };
        }
        let delta = (v[j] - dot(row, k)) * beta;
        for i in 0..width {
            row[i] += delta * k[i];
        }
        output[j] = dot(row, q) * scale;
    }
}

// ------------------------=
// FUNC: finite
// DESC: Rejects nonfinite intermediate results before they can become committed sequence state.
// ------------------=
pub(super) fn finite(x: &[f32]) -> Result<(), Error> {
    if x.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(Error::Format)
    }
}

// ------------------------=
// FUNC: prepare_q8
// DESC: Quantizes at most four 256-value blocks using Prism's signed-maximum scale and ties-to-even rounding.
// ------------------=
pub(super) fn prepare_q8(
    input: &[f32],
    packed: &mut [f32],
    scales: &mut [f32],
    cursor: &mut usize,
) -> Result<bool, Error> {
    if input.is_empty()
        || input.len() > 17408
        || input.len() % 256 != 0
        || packed.len() < input.len() / 4
        || scales.len() < input.len() / 256
        || *cursor > input.len() / 256
    {
        return Err(Error::Format);
    }
    let end = (*cursor + 4).min(input.len() / 256);
    for block in *cursor..end {
        let x = &input[block * 256..(block + 1) * 256];
        let mut maximum = 0.0f32;
        for &v in x {
            if !v.is_finite() {
                return Err(Error::Format);
            }
            if v.abs() > maximum.abs() {
                maximum = v;
            }
        }
        if maximum == 0.0 {
            scales[block] = 0.0;
            packed[block * 64..(block + 1) * 64].fill(0.0);
            continue;
        }
        let inverse = -127.0 / maximum;
        if !inverse.is_finite() {
            return Err(Error::Format);
        }
        scales[block] = 1.0 / inverse;
        for group in 0..64 {
            let mut word = 0u32;
            for lane in 0..4 {
                let scaled = inverse * x[group * 4 + lane];
                let rounded =
                    (((scaled + 12582912.0).to_bits() & 0x007fffff) as i32 - 0x00400000).min(127);
                if rounded < -128 {
                    return Err(Error::Format);
                }
                word |= (rounded as i8 as u8 as u32) << (lane * 8);
            }
            // Bit storage only: never perform floating-point arithmetic on these packed cache cells.
            packed[block * 64 + group] = f32::from_bits(word);
        }
    }
    *cursor = end;
    Ok(end == input.len() / 256)
}

// ------------------------=
// FUNC: assert_same_bits
// DESC: Checks complete vector equality, including signed zeros and untouched state outside a native slice.
// ------------------=
fn assert_same_bits(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(
            a.to_bits(),
            b.to_bits(),
            "index={i} actual={a} expected={b}"
        );
    }
}

// ------------------------=
// FUNC: hardware_adapters_match_scalar_oracles
// DESC: Compares native hardware operators with retained pre-adapter scalar behavior on actual fixed-width math shapes.
// ------------------=
#[test]
fn hardware_adapters_match_scalar_oracles() {
    for count in [0, 128, 5120, 17408] {
        let a: Vec<f32> = (0..count)
            .map(|i| ((i * 67 % 127) as f32 - 63.0) / 32.0)
            .collect();
        let b: Vec<f32> = (0..count)
            .map(|i| ((i * 17 % 97) as f32 - 48.0) / 64.0)
            .collect();
        assert_eq!(super::dot(&a, &b).to_bits(), dot(&a, &b).to_bits());
    }
    let input: Vec<f32> = (0..128)
        .map(|i| ((i * 19 % 101) as f32 - 50.0) / 32.0)
        .collect();
    let mut weight_bytes = vec![0u8];
    weight_bytes.extend((0..128).flat_map(|i| (((i % 13 + 1) as f32) / 16.0).to_le_bytes()));
    let w = Tensor {
        name: b"unaligned.norm",
        rank: 1,
        dimensions: [128, 1, 1, 1],
        kind: 0,
        data: &weight_bytes[1..],
    };
    let mut actual = vec![0.0; 128];
    let mut expected = actual.clone();
    super::rms(&input, &mut actual, w);
    rms(&input, &mut expected, w);
    assert_same_bits(&actual, &expected);
    actual.copy_from_slice(&input);
    expected.copy_from_slice(&input);
    super::rms_in_place(&mut actual, w);
    rms_in_place(&mut expected, w);
    assert_same_bits(&actual, &expected);
    for seed in [input.clone(), vec![0.0; 128], vec![1e-10; 128]] {
        actual.copy_from_slice(&seed);
        expected.copy_from_slice(&seed);
        super::l2(&mut actual);
        l2(&mut expected);
        assert_same_bits(&actual, &expected);
    }
    for width in [1024, 5120, 6144, 17408] {
        let input: Vec<f32> = (0..width)
            .map(|i| ((i * 29 % 137) as f32 - 68.0) / 64.0)
            .collect();
        let signs: Vec<u8> = (0..width)
            .flat_map(|i| (if i % 3 == 1 { -1i32 } else { 1 }).to_le_bytes())
            .collect();
        let mut actual = input.clone();
        let mut expected = input.clone();
        super::hadamard(&mut actual);
        hadamard(&mut expected);
        assert_same_bits(&actual, &expected);
        for grouped in [false, width == 6144] {
            super::transform(&input, &mut actual, &signs, grouped);
            transform(&input, &mut expected, &signs, grouped);
            assert_same_bits(&actual, &expected);
        }
        actual.copy_from_slice(&input);
        expected.copy_from_slice(&input);
        super::unrotate_embedding(&mut actual, &signs);
        unrotate_embedding(&mut expected, &signs);
        assert_same_bits(&actual, &expected);
        let mut actual_q8 = vec![0.0; width / 4];
        let mut expected_q8 = actual_q8.clone();
        let mut actual_scale = vec![0.0; width / 256];
        let mut expected_scale = actual_scale.clone();
        let mut a_cursor = 0;
        let mut e_cursor = 0;
        loop {
            let actual_done = super::super::simd::prepare_q8(
                &input,
                &mut actual_q8,
                &mut actual_scale,
                &mut a_cursor,
            )
            .unwrap();
            let expected_done =
                prepare_q8(&input, &mut expected_q8, &mut expected_scale, &mut e_cursor).unwrap();
            assert_eq!((a_cursor, actual_done), (e_cursor, expected_done));
            assert_same_bits(&actual_q8, &expected_q8);
            assert_same_bits(&actual_scale, &expected_scale);
            if actual_done {
                break;
            }
        }
    }
    let old: Vec<f32> = (0..128 * 128)
        .map(|i| ((i * 23 % 113) as f32 - 56.0) / 512.0)
        .collect();
    let old_bits: Vec<u32> = old.iter().map(|v| v.to_bits()).collect();
    let k: Vec<f32> = (0..128)
        .map(|i| ((i * 3 % 11) as f32 - 5.0) / 32.0)
        .collect();
    for zero in [false, true] {
        for first in [0, 64, 120] {
            let mut actual = vec![12345.0; old.len()];
            let mut expected = actual.clone();
            let mut actual_out = vec![98765.0; 128];
            let mut expected_out = actual_out.clone();
            super::delta_rows(
                &old,
                &mut actual,
                &input,
                &k,
                &input,
                &mut actual_out,
                0.875,
                0.375,
                first,
                zero,
            );
            delta_rows(
                &old,
                &mut expected,
                &input,
                &k,
                &input,
                &mut expected_out,
                0.875,
                0.375,
                first,
                zero,
            );
            assert_same_bits(&actual, &expected);
            assert_same_bits(&actual_out, &expected_out);
            assert_eq!(
                old.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                old_bits
            );
        }
    }
    let gates: Vec<f32> = (0..1024).map(|i| (i as f32 - 512.0) / 32.0).collect();
    let up: Vec<f32> = (0..1024)
        .map(|i| ((i * 7 % 37) as f32 - 18.0) / 16.0)
        .collect();
    for silu_gate in [false, true] {
        let mut actual = up.clone();
        super::gated_values(&mut actual, &gates, silu_gate);
        for i in 0..1024 {
            let expected = up[i]
                * if silu_gate {
                    silu(gates[i])
                } else {
                    sigmoid(gates[i])
                };
            assert!((actual[i] - expected).abs() <= 4.0 * f32::EPSILON * (1.0 + expected.abs()));
        }
    }
    let mut actual = gates.clone();
    super::swiglu(&mut actual, &up);
    for i in 0..1024 {
        let expected = silu(gates[i]) * up[i];
        assert!((actual[i] - expected).abs() <= 4.0 * f32::EPSILON * (1.0 + expected.abs()));
    }
}

// ------------------------=
// FUNC: attention_slices_preserve_accumulation_and_bounds
// DESC: Checks 32-position native score/value slices against scalar order, partial tails, and persistent output sentinels.
// ------------------=
#[test]
fn attention_slices_preserve_accumulation_and_bounds() {
    let stride = 2048;
    let query: Vec<f32> = (0..256)
        .map(|i| ((i * 13 % 71) as f32 - 35.0) / 37.0)
        .collect();
    for count in [1usize, 33, 618, 4096] {
        let cache: Vec<f32> = (0..(count - 1) * stride + 256)
            .map(|i| ((i * 23 % 113) as f32 - 56.0) / 67.0)
            .collect();
        let mut actual_scores = vec![9876.0; count + 1];
        let expected_scores: Vec<f32> = (0..count)
            .map(|t| dot(&query, &cache[t * stride..t * stride + 256]) * (1.0 / 16.0))
            .collect();
        let mut maximum = f32::NEG_INFINITY;
        for first in (0..count).step_by(32) {
            let end = (first + 32).min(count);
            super::scores(
                &query,
                &cache[first * stride..],
                stride,
                &mut actual_scores[first..end],
                &mut maximum,
            )
            .unwrap();
            assert_same_bits(&actual_scores[..end], &expected_scores[..end]);
            assert!(actual_scores[end..].iter().all(|x| *x == 9876.0));
            let expected_max = expected_scores[..end]
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(maximum.to_bits(), expected_max.to_bits());
        }
        let mut expected_weights = expected_scores.clone();
        let mut sum = 0.0f64;
        for x in &mut expected_weights {
            *x = libm::expf(*x - maximum);
            sum += *x as f64;
        }
        let inverse = 1.0 / sum as f32;
        for x in &mut expected_weights {
            *x *= inverse;
        }
        super::softmax(&mut actual_scores[..count], maximum);
        for (a, b) in actual_scores[..count].iter().zip(&expected_weights) {
            assert!((a - b).abs() <= 4.0 * f32::EPSILON * b.abs().max(f32::MIN_POSITIVE));
        }
        assert_eq!(actual_scores[count], 9876.0);
        let mut actual = vec![0.25; 258];
        let mut expected = actual.clone();
        for first in (0..count).step_by(32) {
            let end = (first + 32).min(count);
            super::values(
                &cache[first * stride..],
                &actual_scores[first..end],
                stride,
                &mut actual[1..257],
            );
            for t in first..end {
                for i in 0..256 {
                    expected[1 + i] += actual_scores[t] * cache[t * stride + i];
                }
            }
            assert_same_bits(&actual, &expected);
        }
    }
    let mut score = [123.0];
    let mut maximum = f32::NEG_INFINITY;
    assert!(super::scores(&query, &[f32::NAN; 256], 256, &mut score, &mut maximum).is_err());
    assert_eq!(score, [123.0]);
    assert_eq!(maximum, f32::NEG_INFINITY);
}
