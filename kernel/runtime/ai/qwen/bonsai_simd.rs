//! Bounded PQ2 x Q8_K CPU adapters with pointer-only ARM64 soft-float entrypoints.
use super::{Error, Tensor};

pub(super) const CACHE_FLOATS: usize = 17408 / 256 + 17408 / 4;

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
// DESC: Evaluates up to 32 packed rows against immutable Q8 activations; BSP callers request at most eight.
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
        || output.len() > 32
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
/// rows output floats, and CACHE_FLOATS cache floats. At most 32 rows and 17408 columns.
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
    if kind != 142 || width == 0 || width > 17408 || width % 256 != 0 || rows > 32 {
        out.fill(f32::NAN);
        return;
    }
    let cache = unsafe { core::slice::from_raw_parts_mut(cache, CACHE_FLOATS) };
    let (scales, packed) = cache.split_at_mut(width / 256);
    if refresh != 0 {
        let input = unsafe { core::slice::from_raw_parts(input, width) };
        let mut cursor = 0;
        loop {
            match prepare_q8(input, packed, scales, &mut cursor) {
                Ok(true) => break,
                Ok(false) => {}
                Err(_) => {
                    out.fill(f32::NAN);
                    return;
                }
            }
        }
    }
    let t = Tensor {
        name: b"worker.pq2",
        dimensions: [width, rows, 1, 1],
        rank: 2,
        kind,
        data: unsafe { core::slice::from_raw_parts(data, width / 128 * 34 * rows) },
    };
    if packed_rows(t, packed, scales, 0, out).is_err() {
        out.fill(f32::NAN);
    }
}

#[cfg(target_arch = "aarch64")]
extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_pq2_q8_rows
    // DESC: Multiplies packed two-bit weights and signed eight-bit activations with the baseline ARMv8 SIMD ISA.
    // ------------------=
    fn infinity_bonsai_pq2_q8_rows(
        weights: *const u8,
        input: *const i8,
        scales: *const f32,
        output: *mut f32,
        width: usize,
        rows: usize,
    );
}

// No callee-saved registers are modified. Pointer-only ABI is valid on aarch64-unknown-none-softfloat.
#[cfg(target_arch = "aarch64")]
macro_rules! native_pq2 {
    ($enter:literal, $leave:literal) => {
        core::arch::global_asm!(
            ".text", ".arch armv8-a+simd", ".p2align 2", ".globl {packed}", "{packed}:",
            $enter,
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
