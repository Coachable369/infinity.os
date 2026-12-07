//! Bounded hardware math with pointer-only ABI, shared by host acceptance and both native architectures.
use super::{Error, Tensor};
#[cfg(test)]
#[path = "bonsai_math_scalar.rs"]
pub(super) mod scalar_oracle;

extern "C" {
    // ------------------------=
    // FUNC: infinity_bonsai_finite
    // DESC: Checks at most 16384 float bit patterns with native SIMD without changing values.
    // ------------------=
    fn infinity_bonsai_finite(values:*const f32,count:usize)->i32;
    // ------------------------=
    // FUNC: infinity_bonsai_bf16_rows
    // DESC: Reads BF16 gate weights directly into ordered native dot products.
    // ------------------=
    fn infinity_bonsai_bf16_rows(weights: *const u8, input: *const f32, output: *mut f32,
        width: usize, count: usize);

    // ------------------------=
    // FUNC: infinity_bonsai_residual
    // DESC: Adds bounded residual vectors through a pointer-only hardware-FP ABI.
    // ------------------=
    fn infinity_bonsai_residual(target: *mut f32, source: *const f32, count: usize);

    // ------------------------=
    // FUNC: infinity_bonsai_convolution
    // DESC: Performs bounded convolution/state updates and SiLU with hardware floating point.
    // ------------------=
    fn infinity_bonsai_convolution(old:*const f32,next:*mut f32,input:*const f32,output:*mut f32,
        weights:*const u8,first:usize,count:usize,zero:i32);

    // ------------------------=
    // FUNC: infinity_bonsai_dot
    // DESC: Computes F32 products and ordered F64 accumulation in native hardware.
    // ------------------=
    fn infinity_bonsai_dot(a: *const f32, b: *const f32, count: usize, output: *mut f32);
    // ------------------------=
    // FUNC: infinity_bonsai_delta_rows
    // DESC: Advances at most eight GDN rows through integer/pointer ABI parameters.
    // ------------------=
    fn infinity_bonsai_delta_rows(
        old: *const f32,
        next: *mut f32,
        q: *const f32,
        k: *const f32,
        v: *const f32,
        output: *mut f32,
        decay: *const f32,
        beta: *const f32,
        width: usize,
        first: usize,
        zero: i32,
    );
    // ------------------------=
    // FUNC: infinity_bonsai_norm
    // DESC: Applies learned RMS or L2 with ordered F64 squared sums and unaligned weight reads.
    // ------------------=
    fn infinity_bonsai_norm(
        input: *const f32,
        output: *mut f32,
        weights: *const u8,
        count: usize,
        l2: i32,
    );
    // ------------------------=
    // FUNC: infinity_bonsai_hadamard
    // DESC: Applies the existing 1024-wide butterfly order in hardware FP.
    // ------------------=
    fn infinity_bonsai_hadamard(values: *mut f32, count: usize);
    // ------------------------=
    // FUNC: infinity_bonsai_transform
    // DESC: Handles signs and optional GDN head permutation around the native Hadamard.
    // ------------------=
    fn infinity_bonsai_transform(
        input: *const f32,
        output: *mut f32,
        signs: *const u8,
        count: usize,
        grouped: i32,
        inverse: i32,
    );
    // ------------------------=
    // FUNC: infinity_bonsai_scores
    // DESC: Computes a bounded key-score slice with ordered sums and a persistent maximum.
    // ------------------=
    fn infinity_bonsai_scores(
        query: *const f32,
        keys: *const f32,
        stride: usize,
        count: usize,
        scores: *mut f32,
        maximum: *mut f32,
    ) -> i32;
    // ------------------------=
    // FUNC: infinity_bonsai_softmax
    // DESC: Normalizes one causal head using the existing exponential and Bonsai's F64 sum.
    // ------------------=
    fn infinity_bonsai_softmax(scores: *mut f32, count: usize, maximum: *const f32);
    // ------------------------=
    // FUNC: infinity_bonsai_values
    // DESC: Adds one bounded value slice to the existing attention output.
    // ------------------=
    fn infinity_bonsai_values(
        values: *const f32,
        scores: *const f32,
        stride: usize,
        count: usize,
        output: *mut f32,
    );
    // ------------------------=
    // FUNC: infinity_bonsai_gate
    // DESC: Reuses the existing native exponential with Bonsai's original reciprocal/product order.
    // ------------------=
    fn infinity_bonsai_gate(
        gate: *const f32,
        up: *const f32,
        output: *mut f32,
        count: usize,
        silu: i32,
    );
}

// ------------------------=
// FUNC: scalar
// DESC: Reads a validated, unaligned little-endian F32 parameter without arithmetic.
// ------------------=
pub(super) fn scalar(t: Tensor<'_>, i: usize) -> f32 {
    let at = i * 4;
    f32::from_le_bytes(t.data[at..at + 4].try_into().unwrap())
}

// ------------------------=
// FUNC: dot
// DESC: Sends a bounded vector dot to the native F32-product/F64-sum implementation.
// ------------------=
pub(super) fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert!(a.len() == b.len() && a.len() <= 17408);
    let mut output = 0.0;
    // SAFETY: equal, bounded borrowed slices stay live through the synchronous call.
    unsafe {
        infinity_bonsai_dot(a.as_ptr(), b.as_ptr(), a.len(), &mut output);
    }
    output
}

// ------------------------=
// FUNC: rms
// DESC: Applies the native learned RMS operator with exactly the original squared-sum order.
// ------------------=
pub(super) fn rms(input: &[f32], output: &mut [f32], w: Tensor<'_>) {
    assert!(!input.is_empty() && input.len() <= 17408 && output.len() == input.len());
    assert!(w.kind == 0 && w.data.len() >= input.len() * 4);
    // SAFETY: native weight reads are explicitly unaligned little-endian loads.
    unsafe {
        infinity_bonsai_norm(
            input.as_ptr(),
            output.as_mut_ptr(),
            w.data.as_ptr(),
            input.len(),
            0,
        );
    }
}

// ------------------------=
// FUNC: rms_in_place
// DESC: Normalizes a borrowed head through the native operator's documented in-place path.
// ------------------=
pub(super) fn rms_in_place(x: &mut [f32], w: Tensor<'_>) {
    assert!(!x.is_empty() && x.len() <= 17408 && w.kind == 0 && w.data.len() >= x.len() * 4);
    // SAFETY: the sum is completed before stores and the C implementation accepts identical input/output.
    unsafe {
        infinity_bonsai_norm(x.as_ptr(), x.as_mut_ptr(), w.data.as_ptr(), x.len(), 0);
    }
}

// ------------------------=
// FUNC: l2
// DESC: Implements native max(sqrt(sum), epsilon) normalization without replacing it with RMS.
// ------------------=
pub(super) fn l2(x: &mut [f32]) {
    assert!(!x.is_empty() && x.len() <= 17408);
    // SAFETY: L2 mode never reads the absent weight pointer and permits in-place normalization.
    unsafe {
        infinity_bonsai_norm(x.as_ptr(), x.as_mut_ptr(), core::ptr::null(), x.len(), 1);
    }
}

// ------------------------=
// FUNC: sigmoid
// DESC: Retains the scalar gate used for the small per-head recurrent beta vector.
// ------------------=
pub(super) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + libm::expf(-x))
}

// ------------------------=
// FUNC: silu
// DESC: Retains the scalar SiLU for bounded convolution channels and scalar numerical comparisons.
// ------------------=
pub(super) fn silu(x: f32) -> f32 {
    x * sigmoid(x)
}

// ------------------------=
// FUNC: decay
// DESC: Applies the original pre-exponentiated A and softplus contract to the small per-head gate vector.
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
// FUNC: swiglu
// DESC: Evaluates at most 1024 FFN gates with native exp and the original SiLU-then-up product order.
// ------------------=
pub(super) fn swiglu(gate: &mut [f32], up: &[f32]) {
    assert!(gate.len() == up.len() && gate.len() <= 1024);
    // SAFETY: the native gate operator supports output aliasing its gate input.
    unsafe {
        infinity_bonsai_gate(gate.as_ptr(), up.as_ptr(), gate.as_mut_ptr(), gate.len(), 1);
    }
}

// ------------------------=
// FUNC: gated_values
// DESC: Multiplies an attention head by SiLU or sigmoid through the existing native exp service.
// ------------------=
pub(super) fn gated_values(values: &mut [f32], gate: &[f32], silu_gate: bool) {
    assert!(values.len() == gate.len() && values.len() <= 1024);
    // SAFETY: output aliases only the up input, which is consumed before each corresponding store.
    unsafe {
        infinity_bonsai_gate(
            gate.as_ptr(),
            values.as_ptr(),
            values.as_mut_ptr(),
            values.len(),
            i32::from(silu_gate),
        );
    }
}

// ------------------------=
// FUNC: hadamard
// DESC: Executes bounded 1024-lane Sylvester blocks in hardware without changing butterfly order.
// ------------------=
pub(super) fn hadamard(x: &mut [f32]) {
    assert!(x.len() <= 17408 && x.len() % 1024 == 0);
    unsafe {
        infinity_bonsai_hadamard(x.as_mut_ptr(), x.len());
    }
}

// ------------------------=
// FUNC: grouped_source
// DESC: Retains the pure-integer tiled-to-grouped mapping as the documented GDN coordinate contract.
// ------------------=
pub(super) fn grouped_source(i: usize) -> usize {
    let head = i / 128;
    ((head % 3) * 16 + head / 3) * 128 + i % 128
}

// ------------------------=
// FUNC: transform
// DESC: Applies grouped heads and explicit signs before the native forward Hadamard.
// ------------------=
pub(super) fn transform(input: &[f32], output: &mut [f32], signs: &[u8], grouped: bool) {
    assert!(input.len() == output.len() && input.len() <= 17408 && input.len() % 1024 == 0);
    assert!(signs.len() >= input.len() * 4 && (!grouped || input.len() == 6144));
    unsafe {
        infinity_bonsai_transform(
            input.as_ptr(),
            output.as_mut_ptr(),
            signs.as_ptr(),
            input.len(),
            i32::from(grouped),
            0,
        );
    }
}

// ------------------------=
// FUNC: unrotate_embedding
// DESC: Restores embeddings with signs after the inverse Hadamard through the alias-safe native path.
// ------------------=
pub(super) fn unrotate_embedding(x: &mut [f32], signs: &[u8]) {
    assert!(x.len() <= 17408 && x.len() % 1024 == 0 && signs.len() >= x.len() * 4);
    unsafe {
        infinity_bonsai_transform(x.as_ptr(), x.as_mut_ptr(), signs.as_ptr(), x.len(), 0, 1);
    }
}

// ------------------------=
// FUNC: rope
// DESC: Preserves split-half text MRoPE on the first 64 dimensions of a head.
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
// DESC: Writes at most eight recurrent rows in native hardware while keeping committed state immutable.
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
    assert!(
        width > 0 && width <= 128 && k.len() == width && v.len() >= width && output.len() >= width
    );
    assert!(old.len() >= width * width && new.len() >= width * width && first <= width);
    // SAFETY: each raw range is checked above, the output/state borrows are exclusive, and C touches only eight rows.
    unsafe {
        infinity_bonsai_delta_rows(
            old.as_ptr(),
            new.as_mut_ptr(),
            q.as_ptr(),
            k.as_ptr(),
            v.as_ptr(),
            output.as_mut_ptr(),
            &decay,
            &beta,
            width,
            first,
            i32::from(zero),
        );
    }
}

// ------------------------=
// FUNC: finite
// DESC: Rejects nonfinite intermediate results before they can become committed sequence state.
// ------------------=
pub(super) fn finite(x: &[f32]) -> Result<(), Error> {
    if x.chunks(16384).all(|chunk| unsafe {infinity_bonsai_finite(chunk.as_ptr(),chunk.len())!=0}) {
        Ok(())
    } else {
        Err(Error::Format)
    }
}

// ------------------------=
// FUNC: scores
// DESC: Validates and computes up to 32 causal key scores without resetting the running maximum.
// ------------------=
pub(super) fn scores(
    query: &[f32],
    keys: &[f32],
    stride: usize,
    output: &mut [f32],
    maximum: &mut f32,
) -> Result<(), Error> {
    assert!(query.len() == 256 && stride >= 256 && stride <= 2048 && output.len() <= 32);
    assert!(output.is_empty() || keys.len() >= (output.len() - 1) * stride + 256);
    // SAFETY: the checked strided key range and distinct borrowed output cover every native access.
    let status = unsafe {
        infinity_bonsai_scores(
            query.as_ptr(),
            keys.as_ptr(),
            stride,
            output.len(),
            output.as_mut_ptr(),
            maximum,
        )
    };
    if status == 1 {
        Ok(())
    } else {
        Err(Error::Format)
    }
}

// ------------------------=
// FUNC: softmax
// DESC: Normalizes the same complete bounded causal head as the original softmax phase.
// ------------------=
pub(super) fn softmax(scores: &mut [f32], maximum: f32) {
    assert!(!scores.is_empty() && scores.len() <= 4096);
    // SAFETY: the native operator only updates the borrowed score slice and reads the maximum.
    unsafe {
        infinity_bonsai_softmax(scores.as_mut_ptr(), scores.len(), &maximum);
    }
}

// ------------------------=
// FUNC: values
// DESC: Adds at most 32 causal positions to a 256-lane head while retaining prior slice contributions.
// ------------------=
pub(super) fn values(values: &[f32], scores: &[f32], stride: usize, output: &mut [f32]) {
    assert!(output.len() == 256 && stride >= 256 && stride <= 2048 && scores.len() <= 32);
    assert!(scores.is_empty() || values.len() >= (scores.len() - 1) * stride + 256);
    // SAFETY: checked strided input bounds cover each lane; the exclusive output retains its previous contents.
    unsafe {
        infinity_bonsai_values(
            values.as_ptr(),
            scores.as_ptr(),
            stride,
            scores.len(),
            output.as_mut_ptr(),
        );
    }
}

// ------------------------=
// FUNC: convolution
// DESC: Validates the current channel slice and keeps committed and staged recurrent banks disjoint through the synchronous native call.
// ------------------=
pub(super) fn convolution(old:&[f32],next:&mut[f32],input:&[f32],output:&mut[f32],
    weights:Tensor<'_>,first:usize,end:usize,zero:bool) {
    assert!(first<end&&end<=input.len()&&end-first<=128&&input.len()<=10240);
    assert!(old.len()>=input.len()*3&&next.len()>=input.len()*3&&output.len()==input.len());
    assert!(weights.kind==0&&weights.data.len()>=input.len()*16);
    // SAFETY: validated slices own complete channels and separate mutable state/output storage.
    unsafe{infinity_bonsai_convolution(old.as_ptr(),next.as_mut_ptr(),input.as_ptr(),output.as_mut_ptr(),
        weights.data.as_ptr(),first,end-first,i32::from(zero));}
}

// ------------------------=
// FUNC: residual
// DESC: Preserves scalar F32 residual addition while avoiding soft-float on the native ARM target.
// ------------------=
pub(super) fn residual(target: &mut [f32], source: &[f32]) {
    assert!(target.len() == source.len() && target.len() <= 5120);
    // SAFETY: matching slices bound both pointers; mutable target cannot alias source.
    unsafe { infinity_bonsai_residual(target.as_mut_ptr(), source.as_ptr(), target.len()); }
}

// ------------------------=
// FUNC: bf16_rows
// DESC: Validates the bounded BF16 gate projection before bypassing temporary row dequantization.
// ------------------=
pub(super) fn bf16_rows(t: Tensor<'_>, input: &[f32], first: usize, output: &mut [f32]) -> Result<(), Error> {
    let width = input.len();
    if t.kind != 30 || t.rank != 2 || width == 0 || width > 5120 || t.dimensions != [width, t.dimensions[1], 1, 1]
        || output.len() > 8 || first > t.dimensions[1]
        || output.len() > t.dimensions[1] - first
        || t.data.len() != width.checked_mul(t.dimensions[1]).and_then(|n| n.checked_mul(2)).ok_or(Error::Overflow)? {
        return Err(Error::Format);
    }
    // SAFETY: checked matrix geometry bounds all rows; the output is exclusively borrowed.
    unsafe { infinity_bonsai_bf16_rows(t.data.as_ptr().add(first * width * 2), input.as_ptr(),
        output.as_mut_ptr(), width, output.len()); }
    finite(output)
}

struct DeltaHeads {
    old:*const f32, next:*mut f32, conv:*const f32, output:*mut f32,
    decay:*const f32, beta:*const f32,
    cursor:core::sync::atomic::AtomicUsize, end:usize, zero:bool,
}
// ------------------------=
// FUNC: delta_head_task
// DESC: Claims independent recurrent heads; each eight-row native call retains its original IRQ and arithmetic contract.
// ------------------=
unsafe extern "C" fn delta_head_task(context:*mut core::ffi::c_void) {
    use core::sync::atomic::Ordering;
    let job=&*(context.cast::<DeltaHeads>());
    loop {
        let head=job.cursor.fetch_add(1,Ordering::Relaxed);
        if head>=job.end {break;}
        let qk=(head%16)*128;
        for row in (0..128).step_by(8) {
            infinity_bonsai_delta_rows(job.old.add(head*16384),job.next.add(head*16384),
                job.conv.add(qk),job.conv.add(2048+qk),job.conv.add(4096+head*128),
                job.output.add(head*128),job.decay.add(head),job.beta.add(head),128,row,i32::from(job.zero));
        }
    }
}
// ------------------------=
// FUNC: delta_heads
// DESC: Evaluates at most 48 independent heads and joins all readers before exposing staged state or allowing cancellation.
// ------------------=
pub(super) fn delta_heads(old:&[f32],next:&mut[f32],conv:&[f32],output:&mut[f32],decay:&[f32],beta:&[f32],first:usize,end:usize,zero:bool) {
    assert!(first<end&&end<=48&&old.len()>=48*16384&&next.len()>=48*16384);
    assert!(conv.len()>=10240&&output.len()>=6144&&decay.len()>=48&&beta.len()>=48);
    let mut job=DeltaHeads{old:old.as_ptr(),next:next.as_mut_ptr(),conv:conv.as_ptr(),output:output.as_mut_ptr(),decay:decay.as_ptr(),beta:beta.as_ptr(),cursor:core::sync::atomic::AtomicUsize::new(first),end,zero};
    // Each atomic claim owns one disjoint head; the synchronous join bounds all raw borrows.
    unsafe {super::super::workers::bonsai_parallel(delta_head_task,(&mut job as *mut DeltaHeads).cast());}
}
