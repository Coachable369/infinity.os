//! Bounded PQ2 x Q8_K CPU adapters with pointer-only ARM64 soft-float entrypoints.
use super::{Error, Tensor};

// ------------------------=
// FUNC: has_dot_product
// DESC: Selects the optional ARM integer-dot adapter only when the executing CPU advertises FEAT_DotProd.
// ------------------=
#[cfg(target_arch = "aarch64")]
fn has_dot_product() -> bool {
    use core::sync::atomic::{AtomicU8, Ordering};
    static SUPPORT: AtomicU8 = AtomicU8::new(0);
    let cached=SUPPORT.load(Ordering::Relaxed);
    if cached!=0 {return cached==2;}
    #[cfg(not(target_os="none"))]
    let available=std::arch::is_aarch64_feature_detected!("dotprod");
    #[cfg(target_os="none")]
    let available={
        let features:u64;
        // SAFETY: the native kernel reads its architectural feature register;
        // no optional instruction executes until this capability is present.
        unsafe {core::arch::asm!("mrs {}, ID_AA64ISAR0_EL1",out(reg) features,options(nomem,nostack));}
        (features>>44)&15==1
    };
    SUPPORT.store(if available {2} else {1},Ordering::Relaxed);available
}

// ------------------------=
// FUNC: batch_available
// DESC: Enables production batching only on the measured ARM integer-dot adapter; other targets retain their existing token path.
// ------------------=
pub(super) fn batch_available() -> bool {
    #[cfg(target_arch = "aarch64")]
    { has_dot_product() }
    #[cfg(not(target_arch = "aarch64"))]
    { false }
}

pub(super) const CACHE_FLOATS: usize = 17408 / 256 + 17408 / 4 + 17408 / 128;

#[cfg(test)]
mod performance_tests {
    // ------------------------=
    // FUNC: packed_projection_matches_integer_reference
    // DESC: Benchmarks real native packed projection while checking ordered integer-dot results for every output row.
    // ------------------=
    #[test]
    fn packed_projection_matches_integer_reference() {
        let width=5120;let rows=32;let stride=width/128*34;
        let mut bytes=vec![0u8;stride*rows];
        for (i,block) in bytes.chunks_exact_mut(34).enumerate() {
            block[..2].copy_from_slice(&0x3c00u16.to_le_bytes());
            for (j,value) in block[2..].iter_mut().enumerate() {*value=(i*17+j*37) as u8;}
        }
        let packed:Vec<f32>=(0..width/4).map(|i|f32::from_bits((i as u32).wrapping_mul(0x9173abcd))).collect();
        let scales=vec![0.125; width/256];
        let tensor=super::Tensor {name:b"bench",kind:142,rank:2,dimensions:[width,rows,0,0],data:&bytes};
        let expected:Vec<_>=(0..rows).map(|i|super::packed_scalar(&bytes[i*stride..(i+1)*stride],&packed,&scales)).collect();
        let mut output=vec![0.;rows];
        #[cfg(target_arch="aarch64")]
        {
            let start=std::time::Instant::now();
            // SAFETY: this test supplies complete immutable row and Q8 buffers
            // and an exclusive output. Force the baseline ISA for comparison.
            for _ in 0..1000 {unsafe{super::infinity_bonsai_pq2_q8_rows(bytes.as_ptr(),packed.as_ptr().cast(),
                scales.as_ptr(),std::hint::black_box(output.as_mut_ptr()),width,rows,0);}}
            assert_eq!(output,expected);
            eprintln!("baseline_projection_ns={}",start.elapsed().as_nanos());
        }
        let start=std::time::Instant::now();
        for _ in 0..1000 {super::packed_rows(tensor,&packed,&scales,0,std::hint::black_box(&mut output)).unwrap();}
        eprintln!("packed_projection_ns={}",start.elapsed().as_nanos());
        assert_eq!(output,expected);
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
    // SAFETY: the validated float arena provides width bytes for packed Q8 and width/256 scales.
    let valid = unsafe {
        infinity_bonsai_q8_prepare(
            input.as_ptr(),
            packed.as_mut_ptr().cast::<u8>(),
            scales.as_mut_ptr(),
            input.len(),
            *cursor,
            end,
        )
    };
    if valid == 0 {
        return Err(Error::Format);
    }
    *cursor = end;
    Ok(end == input.len() / 256)
}

// ------------------------=
// FUNC: packed_rows
// DESC: Evaluates bounded packed rows against immutable Q8 activations; BSP callers request at most eight.
// ------------------=
pub(super) fn packed_rows(
    t: Tensor<'_>,
    packed: &[f32],
    scales: &[f32],
    first: usize,
    output: &mut [f32],
) -> Result<(), Error> {
    let width = t.dimensions[0];
    if t.kind != 142
        || t.rank != 2
        || width == 0
        || width > 17408
        || width % 256 != 0
        || output.len() > super::super::workers::BONSAI_CHUNK_ROWS
        || packed.len() < width / 4
        || scales.len() < width / 256
        || first.checked_add(output.len()).ok_or(Error::Overflow)? > t.dimensions[1]
    {
        return Err(Error::Format);
    }
    let stride = width / 128 * 34;
    let begin = first.checked_mul(stride).ok_or(Error::Overflow)?;
    let end = begin
        .checked_add(output.len() * stride)
        .ok_or(Error::Overflow)?;
    let bytes = t.data.get(begin..end).ok_or(Error::Truncated)?;
    #[cfg(target_arch = "aarch64")]
    // SAFETY: all row/cache extents were checked above; only byte loads inspect the packed float representation.
    unsafe {
        infinity_bonsai_pq2_q8_rows(
            bytes.as_ptr(),
            packed.as_ptr().cast::<i8>(),
            scales.as_ptr(),
            output.as_mut_ptr(),
            width,
            output.len(),
            has_dot_product() as usize,
        );
    }
    #[cfg(not(target_arch = "aarch64"))]
    // SAFETY: the same validated packed ranges feed the portable native-C hardware-FP implementation.
    unsafe {
        infinity_bonsai_pq2_q8_portable(
            bytes.as_ptr(),
            packed.as_ptr().cast::<i8>(),
            scales.as_ptr(),
            output.as_mut_ptr(),
            width,
            output.len(),
        );
    }
    super::math::finite(output)
}

// ------------------------=
// FUNC: planarize_q8
// DESC: Deinterleaves at most four prepared Q8 blocks once, allowing every subsequent weight row to use simple contiguous activation planes.
// ------------------=
pub(super) fn planarize_q8(packed: &mut [f32], width: usize, first: usize, end: usize) -> Result<(), Error> {
    if width == 0 || width > 17408 || width % 256 != 0 || packed.len() < width / 4
        || first > end || end > width / 256 || end - first > 4 { return Err(Error::Format); }
    // SAFETY: each admitted 256-byte block is exclusive and the native adapter touches only its bounded range.
    unsafe { infinity_bonsai_q8_planar(packed.as_mut_ptr().cast(), first, end); }
    Ok(())
}

// ------------------------=
// FUNC: batch_rows
// DESC: Shares packed weight loads across three Q8 activation records without changing any per-token accumulation order.
// ------------------=
pub(super) fn batch_rows(t: Tensor<'_>, packed: &[f32], first: usize, output: &mut [f32]) -> Result<(), Error> {
    let width = t.dimensions[0];
    let rows = output.len() / 3;
    if t.kind != 142 || t.rank != 2 || width == 0 || width > 17408 || width % 256 != 0
        || output.len() % 3 != 0 || rows > 8 || packed.len() < 3 * (width / 256 + width / 4)
        || first.checked_add(rows).ok_or(Error::Overflow)? > t.dimensions[1] { return Err(Error::Format); }
    let stride = width / 128 * 34;
    let bytes = t.data.get(first * stride..(first + rows) * stride).ok_or(Error::Truncated)?;
    #[cfg(target_arch = "aarch64")]
    let dot = has_dot_product() as usize;
    #[cfg(not(target_arch = "aarch64"))]
    let dot = 0;
    // SAFETY: validated row, packed and output extents are distinct and live for this bounded native slice.
    unsafe { infinity_bonsai_pq2_q8_batch3(bytes.as_ptr(), packed.as_ptr(), output.as_mut_ptr(), width, rows, dot); }
    super::math::finite(output)
}

extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_q8_planar
    // DESC: Rearranges a bounded Q8 block range with integer byte operations only.
    // ------------------=
    fn infinity_bonsai_q8_planar(packed: *mut u8, first: usize, end: usize);
    // ------------------------=
    // FUNC: infinity_bonsai_pq2_q8_batch3
    // DESC: Supplies native three-token weight reuse through a pointer-only ABI on both architectures.
    // ------------------=
    fn infinity_bonsai_pq2_q8_batch3(data: *const u8, packed: *const f32,
        output: *mut f32, width: usize, rows: usize, dot_product: usize);
}

// ------------------------=
// FUNC: packed_scalar
// DESC: Implements the pinned generic PQ2/Q8_K integer-dot and per-128-weight scale accumulation order.
// ------------------=
#[cfg(test)]
pub(super) fn packed_scalar(bytes: &[u8], packed: &[f32], scales: &[f32]) -> f32 {
    let mut total = 0.0f32;
    for (block, data) in bytes.chunks_exact(34).enumerate() {
        let weight_scale = super::super::quant::half(u16::from_le_bytes([data[0], data[1]]));
        let mut sum = 0i32;
        for j in 0..32 {
            let word = packed[block * 32 + j].to_bits();
            for lane in 0..4 {
                let activation = ((word >> (lane * 8)) as u8) as i8;
                let coefficient = ((data[j + 2] >> (lane * 2)) & 3) as i32 - 1;
                sum += coefficient * activation as i32;
            }
        }
        total += (weight_scale * scales[block / 2]) * sum as f32;
    }
    total
}

// ------------------------=
// FUNC: worker_rows
// DESC: Adapts existing worker-owned copied input and cache storage to the Bonsai-only packed kernel.
// ------------------=
/// Safety: distinct live ranges must cover width input floats, rows packed matrix rows,
/// rows output floats, and CACHE_FLOATS cache floats. At most 128 rows and 17408 columns.
/// A zero refresh requires a cache previously prepared for this exact input and width.
pub(super) unsafe fn worker_rows(
    kind: u32,
    data: *const u8,
    input: *const f32,
    width: usize,
    rows: usize,
    output: *mut f32,
    cache: *mut f32,
    refresh: i32,
) {
    let out = unsafe { core::slice::from_raw_parts_mut(output, rows) };
    if kind != 142 || width == 0 || width > 17408 || width % 256 != 0 || rows > super::super::workers::BONSAI_CHUNK_ROWS {
        out.fill(f32::NAN);
        return;
    }
    let cache = unsafe { core::slice::from_raw_parts_mut(cache, CACHE_FLOATS) };
    let (scales, rest) = cache.split_at_mut(width / 256);
    let (packed, bias) = rest.split_at_mut(width / 4);
    let planar = batch_available();
    if refresh != 0 {
        let input = unsafe { core::slice::from_raw_parts(input, width) };
        let mut cursor = 0;
        loop {
            let first = cursor;
            let result = prepare_q8(input, packed, scales, &mut cursor);
            if result.is_err() { out.fill(f32::NAN); return; }
            if planar {
                // SAFETY: cache supplies width bytes and one aligned integer per 128 input values.
                unsafe { infinity_bonsai_q8_planar_sums(packed.as_mut_ptr().cast(), bias.as_mut_ptr().cast(), first, cursor); }
            }
            if result == Ok(true) { break; }
        }
    }
    let t = Tensor {
        name: b"worker.pq2",
        dimensions: [width, rows, 1, 1],
        rank: 2,
        kind,
        data: unsafe { core::slice::from_raw_parts(data, width / 128 * 34 * rows) },
    };
    if planar {
        // SAFETY: queue admission bounds width/rows; refreshed mailbox-owned cache retains this exact activation record.
        unsafe { infinity_bonsai_pq2_planar_rows(data, packed.as_ptr().cast(), scales.as_ptr(),
            bias.as_ptr().cast(), out.as_mut_ptr(), width, rows, 1); }
    } else if packed_rows(t, packed, scales, 0, out).is_err() {
        out.fill(f32::NAN);
    }
}

#[cfg(target_arch = "aarch64")]
extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_pq2_q8_rows
    // DESC: Multiplies packed weights and signed activations using baseline ARMv8 SIMD or the detected optional DotProd adapter.
    // ------------------=
    fn infinity_bonsai_pq2_q8_rows(
        weights: *const u8,
        input: *const i8,
        scales: *const f32,
        output: *mut f32,
        width: usize,
        rows: usize,
        dot_product: usize,
    );
}

// No callee-saved registers are modified. Pointer-only ABI is valid on aarch64-unknown-none-softfloat.
#[cfg(target_arch = "aarch64")]
macro_rules! native_pq2 {
    ($enter:literal, $leave:literal) => {
        core::arch::global_asm!(
            ".text", ".arch armv8-a+simd", ".p2align 2", ".globl {packed}", "{packed}:",
            $enter,
            "cbnz x6, 20f",
            // x0=weights x1=Q8 bytes x2=scales x3=output x4=width x5=rows.
            "cbz x5, 8f", "adr x12, 9f", "ld1 {{v5.16b, v6.16b}}, [x12]",
            "movi v7.16b, #3", "movi v16.16b, #1",
            "1:",
            "mov x6, x1", "mov x7, x2", "lsr x8, x4, #8", "movi v30.4s, #0",
            "2:",
            "ldr s28, [x7], #4", "mov x11, #2",
            "3:",
            // Tensor byte slices need not be half-aligned; preserve little-endian H bits with byte-lane loads.
            "ld1 {{v29.b}}[0], [x0], #1", "ld1 {{v29.b}}[1], [x0], #1",
            "fcvt s29, h29", "fmul s29, s29, s28",
            "movi v0.4s, #0", "mov x9, #2",
            "4:",
            // LD1 byte elements require only byte alignment even with SCTLR.A; LDR Q would require 16.
            "ld1 {{v4.16b}}, [x0], #16", "mov x10, #4",
            "5:",
            "tbl v17.16b, {{v4.16b}}, v5.16b", "ushl v17.16b, v17.16b, v6.16b",
            "and v17.16b, v17.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b",
            // Packed activations have only f32 arena alignment, not a 16-byte vector guarantee.
            "ld1 {{v20.16b}}, [x6], #16",
            "smull v21.8h, v17.8b, v20.8b", "smlal2 v21.8h, v17.16b, v20.16b",
            "sadalp v0.4s, v21.8h",
            "ext v4.16b, v4.16b, v4.16b, #4",
            "subs x10, x10, #1", "b.ne 5b", "subs x9, x9, #1", "b.ne 4b",
            "addv s0, v0.4s", "scvtf s0, s0", "fmul s0, s0, s29", "fadd s30, s30, s0",
            "subs x11, x11, #1", "b.ne 3b", "subs x8, x8, #1", "b.ne 2b",
            "str s30, [x3], #4", "subs x5, x5, #1", "b.ne 1b",
            "b 8f",
            // The optional adapter deinterleaves Q8 once per 64 activations,
            // then consumes four packed weight planes with integer dot products.
            ".arch armv8.2-a+dotprod", "20:", "cbz x5, 8f",
            // Two independent output rows reuse one deinterleaved activation load.
            // Each row preserves its original block/scalar accumulation order.
            "movi v7.16b, #3", "movi v16.16b, #1", "cmp x5, #2", "b.lo 21f",
            "lsr x13, x4, #7", "mov x14, #34", "mul x13, x13, x14",
            "40:", "add x12, x0, x13", "mov x6, x1", "mov x7, x2", "lsr x8, x4, #8",
            "movi v30.4s, #0", "movi v27.4s, #0",
            "41:", "ldr s28, [x7], #4", "mov x11, #2",
            "42:", "ld1 {{v29.b}}[0], [x0], #1", "ld1 {{v29.b}}[1], [x0], #1",
            "ld1 {{v31.b}}[0], [x12], #1", "ld1 {{v31.b}}[1], [x12], #1",
            "fcvt s29, h29", "fcvt s31, h31", "fmul s29, s29, s28", "fmul s31, s31, s28",
            "movi v0.4s, #0", "movi v1.4s, #0", "mov x9, #2",
            "43:", "ld1 {{v4.16b}}, [x0], #16", "ld1 {{v5.16b}}, [x12], #16",
            "ld4 {{v20.16b, v21.16b, v22.16b, v23.16b}}, [x6], #64",
            "and v17.16b, v4.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v20.16b",
            "and v18.16b, v5.16b, v7.16b", "sub v18.16b, v18.16b, v16.16b", "sdot v1.4s, v18.16b, v20.16b",
            "ushr v17.16b, v4.16b, #2", "and v17.16b, v17.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v21.16b",
            "ushr v18.16b, v5.16b, #2", "and v18.16b, v18.16b, v7.16b", "sub v18.16b, v18.16b, v16.16b", "sdot v1.4s, v18.16b, v21.16b",
            "ushr v17.16b, v4.16b, #4", "and v17.16b, v17.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v22.16b",
            "ushr v18.16b, v5.16b, #4", "and v18.16b, v18.16b, v7.16b", "sub v18.16b, v18.16b, v16.16b", "sdot v1.4s, v18.16b, v22.16b",
            "ushr v17.16b, v4.16b, #6", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v23.16b",
            "ushr v18.16b, v5.16b, #6", "sub v18.16b, v18.16b, v16.16b", "sdot v1.4s, v18.16b, v23.16b",
            "subs x9, x9, #1", "b.ne 43b", "addv s0, v0.4s", "addv s1, v1.4s", "scvtf s0, s0", "scvtf s1, s1",
            "fmul s0, s0, s29", "fmul s1, s1, s31", "fadd s30, s30, s0", "fadd s27, s27, s1",
            "subs x11, x11, #1", "b.ne 42b", "subs x8, x8, #1", "b.ne 41b",
            "str s30, [x3], #4", "str s27, [x3], #4", "mov x0, x12", "sub x5, x5, #2",
            "cmp x5, #2", "b.hs 40b", "cbz x5, 8f",

            "movi v7.16b, #3", "movi v16.16b, #1",
            "21:", "mov x6, x1", "mov x7, x2", "lsr x8, x4, #8", "movi v30.4s, #0",
            "22:", "ldr s28, [x7], #4", "mov x11, #2",
            "23:", "ld1 {{v29.b}}[0], [x0], #1", "ld1 {{v29.b}}[1], [x0], #1",
            "fcvt s29, h29", "fmul s29, s29, s28", "movi v0.4s, #0", "mov x9, #2",
            "24:", "ld1 {{v4.16b}}, [x0], #16", "ld4 {{v20.16b, v21.16b, v22.16b, v23.16b}}, [x6], #64",
            "and v17.16b, v4.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v20.16b",
            "ushr v17.16b, v4.16b, #2", "and v17.16b, v17.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v21.16b",
            "ushr v17.16b, v4.16b, #4", "and v17.16b, v17.16b, v7.16b", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v22.16b",
            "ushr v17.16b, v4.16b, #6", "sub v17.16b, v17.16b, v16.16b", "sdot v0.4s, v17.16b, v23.16b",
            "subs x9, x9, #1", "b.ne 24b", "addv s0, v0.4s", "scvtf s0, s0",
            "fmul s0, s0, s29", "fadd s30, s30, s0", "subs x11, x11, #1", "b.ne 23b",
            "subs x8, x8, #1", "b.ne 22b", "str s30, [x3], #4", "subs x5, x5, #1", "b.ne 21b",
            "8:", $leave, "ret",
            ".p2align 4", "9:",
            ".byte 0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3",
            ".byte 0,-2,-4,-6,0,-2,-4,-6,0,-2,-4,-6,0,-2,-4,-6",
            packed = sym infinity_bonsai_pq2_q8_rows,
        );
    };
}

#[cfg(all(target_arch = "aarch64", not(target_os = "none")))]
native_pq2!("", "");

#[cfg(all(target_arch = "aarch64", target_os = "none"))]
native_pq2!(
    "mrs x15, daif\nmsr daifset, #2\nmrs x16, CurrentEL\ncmp x16, #4\nb.ne 90f\nmrs x17, cpacr_el1\norr x17, x17, #0x300000\nmsr cpacr_el1, x17\nisb\nb 91f\n90:\ncmp x16, #8\nb.ne 91f\nmrs x17, cptr_el2\nbic x17, x17, #0x400\nmsr cptr_el2, x17\nisb\n91:",
    "msr daif, x15"
);

extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_q8_prepare
    // DESC: Quantizes at most four Q8 blocks in hardware while retaining the reference rounding contract.
    // ------------------=
    fn infinity_bonsai_q8_prepare(
        input: *const f32,
        packed: *mut u8,
        scales: *mut f32,
        width: usize,
        first: usize,
        end: usize,
    ) -> i32;
    // ------------------------=
    // FUNC: infinity_bonsai_pq2_q8_portable
    // DESC: Provides the shared C packed-dot baseline when the ARM64 SIMD adapter is not selected.
    // ------------------=
    #[cfg(not(target_arch = "aarch64"))]
    fn infinity_bonsai_pq2_q8_portable(
        data: *const u8,
        input: *const i8,
        scales: *const f32,
        output: *mut f32,
        width: usize,
        rows: usize,
    );
}

extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_q8_planar_sums
    // DESC: Prepares activation planes and integer bias inside a bounded exclusive worker cache.
    // ------------------=
    fn infinity_bonsai_q8_planar_sums(packed: *mut u8, bias: *mut i32, first: usize, end: usize);
    // ------------------------=
    // FUNC: infinity_bonsai_pq2_planar_rows
    // DESC: Evaluates validated planar activations using exact integer dots and original ordered scale accumulation.
    // ------------------=
    fn infinity_bonsai_pq2_planar_rows(data: *const u8, input: *const i8, scales: *const f32,
        bias: *const i32, output: *mut f32, width: usize, rows: usize, dot: usize);
}
