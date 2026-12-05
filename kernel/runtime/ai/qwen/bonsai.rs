//! Native Bonsai 2 27B, pinned to Prism rev839bd57023c1558945afea70a74fa83c054f35f9.
//!
//! Single-sequence text execution; shared Q8_K activations and optional existing LLM matrix workers.
//! No allocation or OS calls; worker jobs own copied activations and staging output.
//! Caller owns model bytes and the exclusive arena for the engine's entire lifetime.
//! GDN state is double buffered. Partial tokens never modify the committed bank.
//! Rewinding an older prefix replays retained token IDs through bounded `step` calls;
//! `resume_prefix` reports the logical retained prefix, not replay's internal cursor.
//! Numerical acceptance against pinned Prism remains a separate host/target gate.
use super::{
    gguf::{Error, Model, Tensor},
    metrics::Profile,
    quant,
    transformer::Progress,
};
#[path = "bonsai_math.rs"]
mod math;
#[path = "bonsai_pq2.rs"]
mod pq2;
#[path = "bonsai_simd.rs"]
mod simd;
#[path = "bonsai_weights.rs"]
mod weights;
use weights::{Attention, Layer, Weights};

#[cfg(test)]
#[path = "../../../../tools/bonsai-engine-tests.rs"]
mod operator_tests;

pub const CONTEXT: usize = 4096;
pub const WIDTH: usize = 5120;
pub const HIDDEN: usize = 17408;
pub const VOCAB: usize = 248320;
const KV_WIDTH: usize = 1024;
const INNER: usize = 6144;
const CONV: usize = 10240;
const STATE: usize = 48 * 128 * 128;
const RECURRENT_LAYER: usize = STATE + CONV * 3;
const BANK: usize = 48 * RECURRENT_LAYER;
const KV: usize = 16 * CONTEXT * KV_WIDTH * 2;
const WORK: usize = WIDTH * 3
    + 12288
    + KV_WIDTH * 2
    + INNER * 2
    + CONV
    + HIDDEN * 4
    + CONTEXT
    + VOCAB
    + 96
    + CONTEXT
    + pq2::TABLE_FLOATS;

// ------------------------=
// FUNC: required_floats
// DESC: Returns exact exclusive arena capacity for 4096 KV positions and two GDN state banks.
// ------------------=
pub const fn required_floats() -> usize {
    KV + BANK * 2 + WORK
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Embed,
    Norm,
    Q,
    K,
    V,
    Z,
    Alpha,
    Beta,
    Conv,
    L2,
    Delta,
    GatedNorm,
    HeadNorm,
    Cache,
    Scores,
    Softmax,
    Values,
    AttnOut,
    Post,
    Gate,
    Up,
    Silu,
    Down,
    Residual,
    FinalNorm,
    Logits,
    Commit,
}

#[derive(Default)]
struct MatrixWork {
    pending: bool,
    readers: bool,
}

/// Host acceptance state; row counts describe completed writes to the uncommitted GDN bank.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceptanceProgress {
    pub active: bool,
    pub cancelled: bool,
    pub prefix: usize,
    pub position: usize,
    pub layer: usize,
    pub worker_pending: bool,
    /// Zero before GDN updates; each completed slice adds eight 128-float state rows, up to 6144.
    pub first_recurrent_rows_written: usize,
}
impl MatrixWork {
    // ------------------------=
    // FUNC: discard
    // DESC: Invalidates this engine's pending matrix while retaining model lifetime until readers retire.
    // ------------------=
    fn discard(&mut self) {
        if self.pending {
            super::workers::discard();
        }
        self.pending = false;
    }
}

pub struct Engine<'a, 'b> {
    pub capacity: usize,
    pub profile: Profile,
    weights: Weights<'a>,
    block: Layer<'a>,
    kv: &'b mut [f32],
    state0: &'b mut [f32],
    state1: &'b mut [f32],
    x: &'b mut [f32],
    normalized: &'b mut [f32],
    projected: &'b mut [f32],
    q: &'b mut [f32],
    k: &'b mut [f32],
    v: &'b mut [f32],
    z: &'b mut [f32],
    attention: &'b mut [f32],
    conv: &'b mut [f32],
    gate: &'b mut [f32],
    up: &'b mut [f32],
    row: &'b mut [f32],
    transformed: &'b mut [f32],
    scores: &'b mut [f32],
    logits: &'b mut [f32],
    alpha: &'b mut [f32],
    beta: &'b mut [f32],
    history: &'b mut [f32],
    lookup: &'b mut [f32],
    prepared: usize,
    packed_matvec: bool,
    matrix: MatrixWork,
    position: usize,
    prefix: usize,
    bank: bool,
    phase: Phase,
    layer: usize,
    cursor: usize,
    head: usize,
    maximum: f32,
    best: u32,
    active: bool,
    cancelled: bool,
    predict: bool,
    logits_valid: bool,
    pending: u32,
    angles: [(f32, f32); 32],
}

impl<'a, 'b> Engine<'a, 'b> {
    // ------------------------=
    // FUNC: required_floats
    // DESC: Exposes the arena requirement through the engine as well as the module API.
    // ------------------=
    pub const fn required_floats() -> usize {
        required_floats()
    }

    // ------------------------=
    // FUNC: new
    // DESC: Validates the full pinned model, then partitions caller memory without clearing large caches.
    // ------------------=
    pub fn new(model: Model<'a>, arena: &'b mut [f32]) -> Result<Self, Error> {
        if arena.len() < required_floats() {
            return Err(Error::Truncated);
        }
        let weights = Weights::load(model)?;
        let block = weights.layer(0)?;
        let (kv, rest) = arena.split_at_mut(KV);
        let (state0, rest) = rest.split_at_mut(BANK);
        let (state1, rest) = rest.split_at_mut(BANK);
        let (x, rest) = rest.split_at_mut(WIDTH);
        let (normalized, rest) = rest.split_at_mut(WIDTH);
        let (projected, rest) = rest.split_at_mut(WIDTH);
        let (q, rest) = rest.split_at_mut(12288);
        let (k, rest) = rest.split_at_mut(KV_WIDTH);
        let (v, rest) = rest.split_at_mut(KV_WIDTH);
        let (z, rest) = rest.split_at_mut(INNER);
        let (attention, rest) = rest.split_at_mut(INNER);
        let (conv, rest) = rest.split_at_mut(CONV);
        let (gate, rest) = rest.split_at_mut(HIDDEN);
        let (up, rest) = rest.split_at_mut(HIDDEN);
        let (row, rest) = rest.split_at_mut(HIDDEN);
        let (transformed, rest) = rest.split_at_mut(HIDDEN);
        let (scores, rest) = rest.split_at_mut(CONTEXT);
        let (logits, rest) = rest.split_at_mut(VOCAB);
        let (alpha, rest) = rest.split_at_mut(48);
        let (beta, rest) = rest.split_at_mut(48);
        let (history, rest) = rest.split_at_mut(CONTEXT);
        let (lookup, _) = rest.split_at_mut(pq2::TABLE_FLOATS);
        Ok(Self {
            capacity: CONTEXT,
            profile: Profile::new(),
            weights,
            block,
            kv,
            state0,
            state1,
            x,
            normalized,
            projected,
            q,
            k,
            v,
            z,
            attention,
            conv,
            gate,
            up,
            row,
            transformed,
            scores,
            logits,
            alpha,
            beta,
            history,
            lookup,
            prepared: 0,
            packed_matvec: true,
            matrix: MatrixWork::default(),
            position: 0,
            prefix: 0,
            bank: false,
            phase: Phase::Embed,
            layer: 0,
            cursor: 0,
            head: 0,
            maximum: f32::NEG_INFINITY,
            best: 0,
            active: false,
            cancelled: false,
            predict: true,
            logits_valid: false,
            pending: 0,
            angles: [(0.0, 1.0); 32],
        })
    }

    // ------------------------=
    // FUNC: capacity
    // DESC: Reports the immutable supported context bound, independent of public-field mutation.
    // ------------------=
    pub fn capacity(&self) -> usize {
        CONTEXT
    }

    // ------------------------=
    // FUNC: profile
    // DESC: Returns counters for bounded steps; phase buckets above fifteen share the last bucket.
    // ------------------=
    pub fn profile(&self) -> Profile {
        self.profile
    }

    // ------------------------=
    // FUNC: reset_profile
    // DESC: Resets timing counters without changing sequence state.
    // ------------------=
    pub fn reset_profile(&mut self) {
        self.profile = Profile::new();
    }

    // ------------------------=
    // FUNC: reset
    // DESC: Invalidates both caches logically; the first token initializes every recurrent row it reads.
    // ------------------=
    pub fn reset(&mut self) {
        self.matrix.discard();
        self.prefix = 0;
        self.position = 0;
        self.bank = false;
        self.active = false;
        self.cancelled = false;
        self.logits_valid = false;
    }

    // ------------------------=
    // FUNC: rewind_prefix
    // DESC: Retains an exact logical token prefix and schedules bounded replay when its GDN state is older.
    // ------------------=
    pub fn rewind_prefix(&mut self, position: usize) {
        self.matrix.discard();
        self.prefix = self.prefix.min(position);
        if self.position > self.prefix {
            self.position = 0;
            self.bank = false;
        }
        self.active = false;
        self.cancelled = false;
        self.logits_valid = false;
    }

    // ------------------------=
    // FUNC: cancel
    // DESC: Makes the next step return Cancelled without touching any tensor or committed state.
    // ------------------=
    pub fn cancel(&mut self) {
        self.matrix.discard();
        self.cancelled = true;
        self.logits_valid = false;
    }

    // ------------------------=
    // FUNC: resume_prefix
    // DESC: Discards the unfinished token and retains any fully completed internal replay positions.
    // ------------------=
    pub fn resume_prefix(&mut self) -> usize {
        self.matrix.discard();
        self.active = false;
        self.cancelled = false;
        self.logits_valid = false;
        self.prefix
    }

    // ------------------------=
    // FUNC: constrained_token
    // DESC: Selects the highest finite permitted logit only after a completed prediction.
    // ------------------=
    pub fn constrained_token(&self, mut permitted: impl FnMut(u32) -> bool) -> Option<u32> {
        if !self.logits_valid {
            return None;
        }
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        for (i, &v) in self.logits.iter().enumerate() {
            if v.is_finite() && v > score && permitted(i as u32) {
                best = Some(i as u32);
                score = v;
            }
        }
        best
    }

    // ------------------------=
    // FUNC: acceptance_logits
    // DESC: Exposes completed raw host logits for independent Prism comparison; stale logits are hidden.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_logits(&self) -> &[f32] {
        if self.logits_valid {
            self.logits
        } else {
            &[]
        }
    }

    // ------------------------=
    // FUNC: acceptance_position
    // DESC: Reports logical prefix and physically reconstructed prefix for host cancellation acceptance.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_position(&self) -> (usize, usize) {
        (self.prefix, self.position)
    }

    // ------------------------=
    // FUNC: acceptance_progress
    // DESC: Reports completed first-layer recurrent writes independently of asynchronous matrix poll counts.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_progress(&self) -> AcceptanceProgress {
        let written = if !self.active || self.phase == Phase::Embed {
            0
        } else if self.layer > 0 {
            48 * 128
        } else {
            match self.phase {
                // Delta advances head/cursor only after the new bank's rows were written and checked.
                Phase::Delta => self.head * 128 + self.cursor,
                Phase::GatedNorm
                | Phase::AttnOut
                | Phase::Post
                | Phase::Gate
                | Phase::Up
                | Phase::Silu
                | Phase::Down
                | Phase::Residual => 48 * 128,
                _ => 0,
            }
        };
        AcceptanceProgress {
            active: self.active,
            cancelled: self.cancelled,
            prefix: self.prefix,
            position: self.position,
            layer: self.layer,
            worker_pending: self.matrix.pending,
            first_recurrent_rows_written: written,
        }
    }

    // ------------------------=
    // FUNC: acceptance_use_packed_matvec
    // DESC: Selects Q8_K packed matvec versus the F32 LUT for host comparison; every native target defaults to Q8_K.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_use_packed_matvec(&mut self, enabled: bool) -> Result<(), Error> {
        if self.active {
            return Err(Error::Format);
        }
        self.packed_matvec = enabled;
        Ok(())
    }

    // ------------------------=
    // FUNC: begin
    // DESC: Schedules one input token with vocabulary prediction after any pending rewind replay.
    // ------------------=
    pub fn begin(&mut self, token: u32) -> Result<Progress, Error> {
        self.begin_with_prediction(token, true)
    }

    // ------------------------=
    // FUNC: begin_with_prediction
    // DESC: Schedules a token without performing tensor work; prefill suppresses final vocabulary projection.
    // ------------------=
    pub fn begin_with_prediction(&mut self, token: u32, predict: bool) -> Result<Progress, Error> {
        if self.active || token as usize >= VOCAB {
            return Err(Error::Format);
        }
        if self.prefix >= CONTEXT {
            return Ok(Progress::ContextFull);
        }
        self.pending = token;
        self.predict = predict;
        self.active = true;
        self.cancelled = false;
        self.logits_valid = false;
        self.advance(Phase::Embed);
        Ok(Progress::Working)
    }

    // ------------------------=
    // FUNC: advance
    // DESC: Transitions to a new bounded phase and resets its local row cursor.
    // ------------------=
    fn advance(&mut self, phase: Phase) {
        self.phase = phase;
        self.cursor = 0;
        self.prepared = 0;
    }

    // ------------------------=
    // FUNC: step
    // DESC: Executes one bounded slice; failures leave the committed bank and logical history unchanged.
    // ------------------=
    pub fn step(&mut self) -> Result<Progress, Error> {
        if self.cancelled {
            self.active = false;
            return Ok(Progress::Cancelled);
        }
        if !self.active {
            return Ok(Progress::Idle);
        }
        let phase = (self.phase as usize).min(15);
        let start = super::workers::clock_ns();
        let result = self.step_inner();
        self.profile
            .record(phase, super::workers::clock_ns().saturating_sub(start));
        if result.is_err() {
            self.matrix.discard();
            self.active = false;
            self.logits_valid = false;
        }
        result
    }

    // ------------------------=
    // FUNC: acceptance_phase
    // DESC: Exposes only the current numeric inference phase for host-side wall-clock profiling without changing target scheduling.
    // ------------------=
    #[cfg(not(target_os = "none"))]
    pub fn acceptance_phase(&self) -> usize { self.phase as usize }

    // ------------------------=
    // FUNC: step_inner
    // DESC: Runs at most eight matrix/state rows, 32 attention positions, or one fixed-width vector phase.
    // ------------------=
    fn step_inner(&mut self) -> Result<Progress, Error> {
        let b = self.block;
        let signs = self.weights.signs;
        match self.phase {
            Phase::Embed => {
                let token = if self.position < self.prefix {
                    self.history[self.position] as u32
                } else {
                    self.pending
                };
                quant::row(self.weights.embedding, token as usize, self.x)?;
                math::unrotate_embedding(self.x, signs[0]);
                math::finite(self.x)?;
                // Iterative frequency multiplication matches the pinned CPU text MRoPE cache.
                let theta_scale = libm::powf(10_000_000.0, -2.0 / 64.0);
                let mut theta = self.position as f32;
                for angle in &mut self.angles {
                    *angle = (libm::sinf(theta), libm::cosf(theta));
                    theta *= theta_scale;
                }
                self.layer = 0;
                self.block = self.weights.layer(0)?;
                self.advance(Phase::Norm);
            }
            Phase::Norm => {
                math::rms(self.x, self.normalized, b.norm);
                math::finite(self.normalized)?;
                self.advance(Phase::Q);
            }
            Phase::Q => {
                let (t, rows, next) = match b.attention {
                    Attention::Full { q, .. } => (q, 12288, Phase::K),
                    Attention::Recurrent { qkv, .. } => (qkv, CONV, Phase::Z),
                };
                if project(
                    t,
                    self.normalized,
                    &mut self.q[..rows],
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[0]),
                    false,
                    &mut self.cursor,
                )? {
                    self.advance(next);
                }
            }
            Phase::K => {
                if let Attention::Full { k, .. } = b.attention {
                    if project(
                        k,
                        self.normalized,
                        self.k,
                        self.row,
                        self.transformed,
                        self.lookup,
                        &mut self.prepared,
                        self.packed_matvec,
                        &mut self.matrix,
                        Some(signs[0]),
                        false,
                        &mut self.cursor,
                    )? {
                        self.advance(Phase::V);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::V => {
                if let Attention::Full { v, .. } = b.attention {
                    if project(
                        v,
                        self.normalized,
                        self.v,
                        self.row,
                        self.transformed,
                        self.lookup,
                        &mut self.prepared,
                        self.packed_matvec,
                        &mut self.matrix,
                        Some(signs[0]),
                        false,
                        &mut self.cursor,
                    )? {
                        self.advance(Phase::HeadNorm);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::Z => {
                if let Attention::Recurrent { z, .. } = b.attention {
                    if project(
                        z,
                        self.normalized,
                        self.z,
                        self.row,
                        self.transformed,
                        self.lookup,
                        &mut self.prepared,
                        self.packed_matvec,
                        &mut self.matrix,
                        Some(signs[0]),
                        false,
                        &mut self.cursor,
                    )? {
                        self.advance(Phase::Alpha);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::Alpha => {
                if let Attention::Recurrent { alpha, .. } = b.attention {
                    if project(
                        alpha,
                        self.normalized,
                        self.alpha,
                        self.row,
                        self.transformed,
                        self.lookup,
                        &mut self.prepared,
                        self.packed_matvec,
                        &mut self.matrix,
                        None,
                        false,
                        &mut self.cursor,
                    )? {
                        self.advance(Phase::Beta);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::Beta => {
                if let Attention::Recurrent { beta, a, dt, .. } = b.attention {
                    if project(
                        beta,
                        self.normalized,
                        self.beta,
                        self.row,
                        self.transformed,
                        self.lookup,
                        &mut self.prepared,
                        self.packed_matvec,
                        &mut self.matrix,
                        None,
                        false,
                        &mut self.cursor,
                    )? {
                        for h in 0..48 {
                            self.alpha[h] =
                                math::decay(self.alpha[h], math::scalar(dt, h), math::scalar(a, h));
                            self.beta[h] = math::sigmoid(self.beta[h]);
                        }
                        math::finite(self.alpha)?;
                        self.advance(Phase::Conv);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::Conv => {
                if let Attention::Recurrent { conv, .. } = b.attention {
                    let base = (self.layer - self.layer / 4) * RECURRENT_LAYER + STATE;
                    let (old, new) = if self.bank {
                        (&*self.state1, &mut *self.state0)
                    } else {
                        (&*self.state0, &mut *self.state1)
                    };
                    let end = (self.cursor + 128).min(CONV);
                    for c in self.cursor..end {
                        let at = base + c * 3;
                        let past = if self.position == 0 {
                            [0.0; 3]
                        } else {
                            [old[at], old[at + 1], old[at + 2]]
                        };
                        let mut sum = 0.0;
                        for j in 0..3 {
                            sum += past[j] * math::scalar(conv, c * 4 + j);
                        }
                        sum += self.q[c] * math::scalar(conv, c * 4 + 3);
                        self.conv[c] = math::silu(sum);
                        new[at] = past[1];
                        new[at + 1] = past[2];
                        new[at + 2] = self.q[c];
                    }
                    math::finite(&self.conv[self.cursor..end])?;
                    self.cursor = end;
                    if end == CONV {
                        self.advance(Phase::L2);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::L2 => {
                let at = self.cursor * 128;
                math::l2(&mut self.conv[at..at + 128]);
                self.cursor += 1;
                if self.cursor == 32 {
                    self.head = 0;
                    self.advance(Phase::Delta);
                }
            }
            Phase::Delta => {
                let base = (self.layer - self.layer / 4) * RECURRENT_LAYER + self.head * 128 * 128;
                let (old, new) = if self.bank {
                    (&*self.state1, &mut *self.state0)
                } else {
                    (&*self.state0, &mut *self.state1)
                };
                let qk = (self.head % 16) * 128;
                let v = self.head * 128;
                math::delta_rows(
                    &old[base..base + 16384],
                    &mut new[base..base + 16384],
                    &self.conv[qk..qk + 128],
                    &self.conv[2048 + qk..2048 + qk + 128],
                    &self.conv[4096 + v..4096 + v + 128],
                    &mut self.attention[v..v + 128],
                    self.alpha[self.head],
                    self.beta[self.head],
                    self.cursor,
                    self.position == 0,
                );
                math::finite(&new[base + self.cursor * 128..base + (self.cursor + 8) * 128])?;
                self.cursor += 8;
                if self.cursor == 128 {
                    self.cursor = 0;
                    self.head += 1;
                    if self.head == 48 {
                        self.advance(Phase::GatedNorm);
                    }
                }
            }
            Phase::GatedNorm => {
                if let Attention::Recurrent { norm, .. } = b.attention {
                    let at = self.cursor * 128;
                    math::rms_in_place(&mut self.attention[at..at + 128], norm);
                    math::gated_values(
                        &mut self.attention[at..at + 128],
                        &self.z[at..at + 128],
                        true,
                    );
                    math::finite(&self.attention[at..at + 128])?;
                    self.cursor += 1;
                    if self.cursor == 48 {
                        self.advance(Phase::AttnOut);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::HeadNorm => {
                if let Attention::Full { qn, kn, .. } = b.attention {
                    if self.cursor < 24 {
                        let at = self.cursor * 512;
                        let head = &mut self.q[at..at + 256];
                        math::rms_in_place(head, qn);
                        math::rope(head, &self.angles);
                        math::finite(head)?;
                    } else {
                        let at = (self.cursor - 24) * 256;
                        let head = &mut self.k[at..at + 256];
                        math::rms_in_place(head, kn);
                        math::rope(head, &self.angles);
                        math::finite(head)?;
                    }
                    self.cursor += 1;
                    if self.cursor == 28 {
                        self.advance(Phase::Cache);
                    }
                } else {
                    return Err(Error::Format);
                }
            }
            Phase::Cache => {
                let base = ((self.layer / 4) * CONTEXT + self.position) * KV_WIDTH * 2;
                self.kv[base..base + KV_WIDTH].copy_from_slice(self.k);
                self.kv[base + KV_WIDTH..base + KV_WIDTH * 2].copy_from_slice(self.v);
                self.head = 0;
                self.maximum = f32::NEG_INFINITY;
                self.advance(Phase::Scores);
            }
            Phase::Scores => {
                let base = (self.layer / 4) * CONTEXT * KV_WIDTH * 2 + (self.head / 6) * 256;
                let end = (self.cursor + 32).min(self.position + 1);
                math::scores(
                    &self.q[self.head * 512..self.head * 512 + 256],
                    &self.kv[base + self.cursor * KV_WIDTH * 2..],
                    KV_WIDTH * 2,
                    &mut self.scores[self.cursor..end],
                    &mut self.maximum,
                )?;
                self.cursor = end;
                if end == self.position + 1 {
                    self.advance(Phase::Softmax);
                }
            }
            Phase::Softmax => {
                math::softmax(&mut self.scores[..=self.position], self.maximum);
                self.attention[self.head * 256..self.head * 256 + 256].fill(0.0);
                self.advance(Phase::Values);
            }
            Phase::Values => {
                let base =
                    (self.layer / 4) * CONTEXT * KV_WIDTH * 2 + KV_WIDTH + (self.head / 6) * 256;
                let end = (self.cursor + 32).min(self.position + 1);
                let out = &mut self.attention[self.head * 256..self.head * 256 + 256];
                math::values(
                    &self.kv[base + self.cursor * KV_WIDTH * 2..],
                    &self.scores[self.cursor..end],
                    KV_WIDTH * 2,
                    out,
                );
                self.cursor = end;
                if end == self.position + 1 {
                    math::gated_values(
                        out,
                        &self.q[self.head * 512 + 256..self.head * 512 + 512],
                        false,
                    );
                    math::finite(out)?;
                    self.head += 1;
                    if self.head == 24 {
                        self.advance(Phase::AttnOut);
                    } else {
                        self.maximum = f32::NEG_INFINITY;
                        self.advance(Phase::Scores);
                    }
                }
            }
            Phase::AttnOut => {
                let (t, grouped) = match b.attention {
                    Attention::Full { out, .. } => (out, false),
                    Attention::Recurrent { out, .. } => (out, true),
                };
                if project(
                    t,
                    self.attention,
                    self.projected,
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[1]),
                    grouped,
                    &mut self.cursor,
                )? {
                    self.advance(Phase::Post);
                }
            }
            Phase::Post => {
                for i in 0..WIDTH {
                    self.x[i] += self.projected[i];
                }
                math::finite(self.x)?;
                math::rms(self.x, self.normalized, b.post);
                math::finite(self.normalized)?;
                self.advance(Phase::Gate);
            }
            Phase::Gate => {
                if project(
                    b.gate,
                    self.normalized,
                    self.gate,
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[0]),
                    false,
                    &mut self.cursor,
                )? {
                    self.advance(Phase::Up);
                }
            }
            Phase::Up => {
                if project(
                    b.up,
                    self.normalized,
                    self.up,
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[0]),
                    false,
                    &mut self.cursor,
                )? {
                    self.advance(Phase::Silu);
                }
            }
            Phase::Silu => {
                let end = (self.cursor + 1024).min(HIDDEN);
                math::swiglu(&mut self.gate[self.cursor..end], &self.up[self.cursor..end]);
                math::finite(&self.gate[self.cursor..end])?;
                self.cursor = end;
                if end == HIDDEN {
                    self.advance(Phase::Down);
                }
            }
            Phase::Down => {
                if project(
                    b.down,
                    self.gate,
                    self.projected,
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[2]),
                    false,
                    &mut self.cursor,
                )? {
                    self.advance(Phase::Residual);
                }
            }
            Phase::Residual => {
                for i in 0..WIDTH {
                    self.x[i] += self.projected[i];
                }
                math::finite(self.x)?;
                self.layer += 1;
                if self.layer == 64 {
                    self.advance(if self.position < self.prefix || !self.predict {
                        Phase::Commit
                    } else {
                        Phase::FinalNorm
                    });
                } else {
                    self.block = self.weights.layer(self.layer)?;
                    self.advance(Phase::Norm);
                }
            }
            Phase::FinalNorm => {
                math::rms(self.x, self.normalized, self.weights.norm);
                math::finite(self.normalized)?;
                self.maximum = f32::NEG_INFINITY;
                self.best = 0;
                self.advance(Phase::Logits);
            }
            Phase::Logits => {
                let first = self.cursor;
                let done = project(
                    self.weights.output,
                    self.normalized,
                    self.logits,
                    self.row,
                    self.transformed,
                    self.lookup,
                    &mut self.prepared,
                    self.packed_matvec,
                    &mut self.matrix,
                    Some(signs[0]),
                    false,
                    &mut self.cursor,
                )?;
                for i in first..self.cursor {
                    if self.logits[i] > self.maximum {
                        self.maximum = self.logits[i];
                        self.best = i as u32;
                    }
                }
                if done {
                    self.advance(Phase::Commit);
                }
            }
            Phase::Commit => {
                self.bank = !self.bank;
                if self.position < self.prefix {
                    self.position += 1;
                    self.advance(Phase::Embed);
                } else {
                    self.history[self.position] = self.pending as f32;
                    self.position += 1;
                    self.prefix = self.position;
                    self.active = false;
                    self.logits_valid = self.predict;
                    return Ok(if self.predict {
                        Progress::Token(self.best)
                    } else {
                        Progress::Prefilled
                    });
                }
            }
        }
        Ok(Progress::Working)
    }
}

impl Drop for Engine<'_, '_> {
    // ------------------------=
    // FUNC: drop
    // DESC: Retires outstanding AP weight readers before the model borrow can end, including after cancellation.
    // ------------------=
    fn drop(&mut self) {
        self.matrix.discard();
        if self.matrix.readers {
            super::workers::drain();
        }
    }
}

// ------------------------=
// FUNC: worker_rows
// DESC: Implements the existing worker queue's typed Bonsai codec callback with worker-owned activation storage.
// ------------------=
/// Safety: pointers cover validated packed rows, width input floats, rows output floats,
/// and at least 4420 cache floats; ranges do not alias. Width <= 17408, rows <= 32.
/// A false refresh requires this exact input and width to have been prepared previously.
pub(crate) unsafe fn worker_rows(
    data: *const u8,
    input: *const f32,
    width: usize,
    rows: usize,
    output: *mut f32,
    cache: *mut f32,
    refresh: bool,
) {
    unsafe {
        simd::worker_rows(
            142,
            data,
            input,
            width,
            rows,
            output,
            cache,
            i32::from(refresh),
        );
    }
}

// ------------------------=
// FUNC: project
// DESC: Polls the existing matrix queue or prepares four Q8 blocks/sixteen LUT groups or evaluates eight rows.
// ------------------=
fn project(
    t: Tensor<'_>,
    input: &[f32],
    output: &mut [f32],
    row: &mut [f32],
    transformed: &mut [f32],
    lookup: &mut [f32],
    prepared: &mut usize,
    packed_matvec: bool,
    matrix: &mut MatrixWork,
    signs: Option<&[u8]>,
    grouped: bool,
    cursor: &mut usize,
) -> Result<bool, Error> {
    let width = t.dimensions[0];
    if input.len() != width
        || output.len() != t.dimensions[1]
        || row.len() < width
        || transformed.len() < width
        || *cursor >= output.len()
    {
        return Err(Error::Format);
    }
    let transformed = &mut transformed[..width];
    if *cursor == 0 && *prepared == 0 && !matrix.pending {
        if let Some(signs) = signs {
            math::transform(input, transformed, signs, grouped);
        } else {
            transformed.copy_from_slice(input);
        }
        math::finite(transformed)?;
    }
    if t.kind == 142 && packed_matvec {
        // SAFETY: the parent service grants exclusive BSP queue ownership. The engine keeps weights alive
        // through Drop/drain; APs copy activations and never retain engine output or recurrent-state pointers.
        if let Some(done) =
            unsafe { super::workers::bonsai_rows(t.data, transformed, output, cursor, worker_rows) }
        {
            matrix.pending = !done;
            matrix.readers = !done;
            if done {
                // The shared worker collector resets its cursor; Bonsai consumes the completed range here.
                *cursor = output.len();
                math::finite(output)?;
            }
            return Ok(done);
        }
        matrix.pending = false;
        matrix.readers = false;
        if *prepared < width / 256 {
            simd::prepare_q8(transformed, lookup, row, prepared)?;
            return Ok(false);
        }
    }
    if t.kind == 142 && !packed_matvec && *prepared < width / 4 {
        // Leave the output cursor unchanged while preparation yields; logit selection sees no stale rows.
        pq2::prepare(transformed, lookup, prepared)?;
        return Ok(false);
    }
    let end = (*cursor + 8).min(output.len());
    if t.kind == 142 {
        if packed_matvec {
            simd::packed_rows(t, lookup, row, *cursor, &mut output[*cursor..end])?;
        } else {
            for i in *cursor..end {
                output[i] = pq2::row(t, i, lookup)?;
            }
        }
        math::finite(&output[*cursor..end])?;
        *cursor = end;
        return Ok(end == output.len());
    }
    for i in *cursor..end {
        quant::row(t, i, &mut row[..width])?;
        output[i] = math::dot(&row[..width], transformed);
        if !output[i].is_finite() {
            return Err(Error::Format);
        }
    }
    *cursor = end;
    Ok(end == output.len())
}
