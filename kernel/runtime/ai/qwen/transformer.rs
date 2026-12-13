//! Shared native CPU forward pass, cooperatively advanced in bounded row batches.
use super::{
    gguf::{Error, Model, Tensor},
    quant,
};
mod hermes;
mod coder;
mod prefill;
pub const CONTEXT: usize = 4096;
pub const WIDTH: usize = 4096;
pub const HIDDEN: usize = 18944;
pub const KV_WIDTH: usize = 1024;
pub const LAYERS: usize = 28;
pub const VOCAB: usize = 152064;
pub const KV_FLOATS: usize = LAYERS * CONTEXT * KV_WIDTH * 2;
pub const WORK_FLOATS: usize = WIDTH * 4 + KV_WIDTH * 2 + HIDDEN * 3 + CONTEXT + VOCAB;
pub const CODER_WORK_FLOATS: usize = WORK_FLOATS + prefill::WORK_FLOATS;

#[cfg(target_arch = "aarch64")]
extern "C" {
    // ------------------------=
    // FUNC: infinity_transformer_rms
    // DESC: Normalizes a validated tensor through the pointer-only native FP boundary.
    // ------------------=
    fn infinity_transformer_rms(input: *const f32, output: *mut f32, count: usize, epsilon: *const f32);
    // ------------------------=
    // FUNC: infinity_transformer_residual
    // DESC: Adds equally sized residual tensors without a floating-point calling convention.
    // ------------------=
    fn infinity_transformer_residual(values: *mut f32, residual: *const f32, count: usize);
    // ------------------------=
    // FUNC: infinity_transformer_rope
    // DESC: Rotates complete validated heads using a contiguous sine/cosine table.
    // ------------------=
    fn infinity_transformer_rope(values: *mut f32, count: usize, rotary: *const f32);
}

#[derive(Clone, Copy)]
struct Layer<'a> {
    biases: Option<[Tensor<'a>; 3]>,
    norm: Tensor<'a>,
    q: Tensor<'a>,
    k: Tensor<'a>,
    v: Tensor<'a>,
    attention: Tensor<'a>,
    ffn_norm: Tensor<'a>,
    gate: Tensor<'a>,
    up: Tensor<'a>,
    down: Tensor<'a>,
}
#[derive(Clone, Copy)]
pub struct Weights<'a> {
    embedding: Tensor<'a>,
    output: Tensor<'a>,
    norm: Tensor<'a>,
    layers: [Layer<'a>; LAYERS],
    ministral: bool,
    hermes: bool,
    coder: bool,
    kv_width: usize,
    heads: usize,
    width: usize,
    hidden: usize,
    vocabulary: usize,
    layer_count: usize,
}
impl<'a> Weights<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Validates the two supported model geometries and resolves every tensor once.
    // ------------------=
    pub fn load(model: Model<'a>) -> Result<Self, Error> {
        let (kind, mut architecture) = model.metadata(b"general.architecture")?;
        let architecture = architecture.string()?;
        let ministral = architecture == b"mistral3";
        if kind != 8 || !ministral {
            return Err(Error::Unsupported);
        }
        let (width, hidden, vocabulary, layer_count) = (3072, 9216, 131072, 26);
        for (key, expected) in [
            (b"mistral3.block_count".as_slice(), layer_count as u32),
            (b"mistral3.embedding_length", width as u32),
            (b"mistral3.feed_forward_length", hidden as u32),
            (b"mistral3.attention.head_count", 32),
            (b"mistral3.attention.head_count_kv", 8),
            (b"mistral3.attention.key_length", 128),
            (b"mistral3.attention.value_length", 128),
        ] {
            let (kind, mut value) = model.metadata(key)?;
            if kind != 4 || value.u32()? != expected {
                return Err(Error::Unsupported);
            }
        }
        for (key, expected) in [
            (b"mistral3.rope.freq_base".as_slice(), 1_000_000f32),
            (b"mistral3.attention.layer_norm_rms_epsilon", 1e-5),
        ] {
            let (kind, mut value) = model.metadata(key)?;
            if kind != 6 || f32::from_bits(value.u32()?) != expected {
                return Err(Error::Unsupported);
            }
        }
        let embedding = checked(model.tensor(b"token_embd.weight")?, width, vocabulary)?;
        if ministral {
            for (key, expected) in [
                (b"mistral3.rope.scaling.factor".as_slice(), 16.0f32),
                (b"mistral3.rope.scaling.yarn_beta_fast", 32.0),
                (b"mistral3.rope.scaling.yarn_beta_slow", 1.0),
                (b"mistral3.attention.temperature_scale", 0.1),
            ] {
                let (kind, mut value) = model.metadata(key)?;
                if kind != 6 || f32::from_bits(value.u32()?) != expected {
                    return Err(Error::Unsupported);
                }
            }
            let (_, mut original) =
                model.metadata(b"mistral3.rope.scaling.original_context_length")?;
            if original.u32()? != 16384 {
                return Err(Error::Unsupported);
            }
        }
        let output = checked(embedding, width, vocabulary)?;
        let norm = checked(model.tensor(b"output_norm.weight")?, width, 1)?;
        let first = load_layer(model, 0, ministral, width, hidden)?;
        let mut layers = [first; LAYERS];
        for (i, layer) in layers.iter_mut().enumerate().take(layer_count).skip(1) {
            *layer = load_layer(model, i, ministral, width, hidden)?;
        }
        Ok(Self {
            embedding,
            output,
            norm,
            layers,
            ministral,
            hermes: false,
            coder: false,
            kv_width: KV_WIDTH,
            heads: 32,
            width,
            hidden,
            vocabulary,
            layer_count,
        })
    }
}
// ------------------------=
// FUNC: checked
// DESC: Enforces a tensor's matrix geometry before any row operation.
// ------------------=
fn checked(t: Tensor<'_>, width: usize, rows: usize) -> Result<Tensor<'_>, Error> {
    if t.dimensions != [width, rows, 1, 1] || t.rank > 2 {
        Err(Error::Format)
    } else {
        Ok(t)
    }
}
// ------------------------=
// FUNC: load_layer
// DESC: Resolves the pinned Ministral decoder block tensors.
// ------------------=
fn load_layer(
    model: Model<'_>,
    layer: usize,
    ministral: bool,
    width: usize,
    hidden: usize,
) -> Result<Layer<'_>, Error> {
    let find = |suffix: &[u8], width, rows| {
        let mut name = [0u8; 64];
        name[..4].copy_from_slice(b"blk.");
        let mut n = 4;
        if layer >= 10 {
            name[n] = b'0' + (layer / 10) as u8;
            n += 1;
        }
        name[n] = b'0' + (layer % 10) as u8;
        n += 1;
        name[n] = b'.';
        n += 1;
        name[n..n + suffix.len()].copy_from_slice(suffix);
        checked(model.tensor(&name[..n + suffix.len()])?, width, rows)
    };
    Ok(Layer {
        biases: None,
        norm: find(b"attn_norm.weight", width, 1)?,
        q: find(b"attn_q.weight", width, WIDTH)?,
        k: find(b"attn_k.weight", width, KV_WIDTH)?,
        v: find(b"attn_v.weight", width, KV_WIDTH)?,
        attention: find(b"attn_output.weight", WIDTH, width)?,
        ffn_norm: find(b"ffn_norm.weight", width, 1)?,
        gate: find(b"ffn_gate.weight", width, hidden)?,
        up: find(b"ffn_up.weight", width, hidden)?,
        down: find(b"ffn_down.weight", hidden, width)?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Idle,
    Working,
    Token(u32),
    Prefilled,
    Cancelled,
    ContextFull,
}
pub struct Engine<'a, 'b> {
    pub(super) weights: Weights<'a>,
    pub(super) capacity: usize,
    kv: &'b mut [f32],
    x: &'b mut [f32],
    normalized: &'b mut [f32],
    q: &'b mut [f32],
    attention: &'b mut [f32],
    k: &'b mut [f32],
    v: &'b mut [f32],
    gate: &'b mut [f32],
    up: &'b mut [f32],
    row: &'b mut [f32],
    scores: &'b mut [f32],
    logits: &'b mut [f32],
    position: usize,
    layer: usize,
    phase: u8,
    cursor: usize,
    cancelled: bool,
    active: bool,
    predict: bool,
    rotary: [[f32; 2]; 64],
    rotary_frequencies: [f32; 64],
    pub profile: super::metrics::Profile,
    batch: Option<prefill::Batch<'b>>,
}
impl Drop for Engine<'_, '_> {
    // ------------------------=
    // FUNC: drop
    // DESC: Preserves weight lifetimes until all AP readers have retired.
    // ------------------=
    fn drop(&mut self) {
        #[cfg(all(target_arch = "aarch64", target_os = "none"))]
        if self.capacity == CONTEXT { super::workers::drain(); }
    }
}
impl<'a, 'b> Engine<'a, 'b> {
    // ------------------------=
    // FUNC: new
    // DESC: Binds caller-owned persistent memory; cache pages are initialized only when written.
    // ------------------=
    pub fn new(
        weights: Weights<'a>,
        kv: &'b mut [f32],
        work: &'b mut [f32],
    ) -> Result<Self, Error> {
        let cache_stride=weights.layer_count * weights.kv_width * 2;
        let capacity = kv.len() / cache_stride;
        if capacity == 0 || capacity > CONTEXT || kv.len() != capacity * cache_stride || work.len() != if weights.coder { CODER_WORK_FLOATS } else { WORK_FLOATS } {
            return Err(Error::Format);
        }
        let (work, batch_work) = work.split_at_mut(WORK_FLOATS);
        let batch = weights.coder.then(||prefill::Batch::new(batch_work, &weights));
        let (x, tail) = work.split_at_mut(weights.width);
        let (normalized, tail) = tail.split_at_mut(weights.width);
        let (q, tail) = tail.split_at_mut(weights.heads * 128);
        let (attention, tail) = tail.split_at_mut(weights.heads * 128);
        let (k, tail) = tail.split_at_mut(weights.kv_width);
        let (v, tail) = tail.split_at_mut(weights.kv_width);
        let (gate, tail) = tail.split_at_mut(weights.hidden);
        let (up, tail) = tail.split_at_mut(weights.hidden);
        let (row, tail) = tail.split_at_mut(HIDDEN);
        let (scores, tail) = tail.split_at_mut(CONTEXT);
        let (logits, _) = tail.split_at_mut(weights.vocabulary);
        let mut rotary_frequencies = [0.0; 64];
        for (i, frequency) in rotary_frequencies.iter_mut().enumerate() {
            *frequency = if weights.hermes {
                hermes::rotary_frequency(i)
            } else {
                rotary_frequency(i, weights.ministral)
            };
        }
        Ok(Self {
            weights,
            capacity,
            kv,
            x,
            normalized,
            q,
            attention,
            k,
            v,
            gate,
            up,
            row,
            scores,
            logits,
            position: 0,
            layer: 0,
            phase: 0,
            cursor: 0,
            cancelled: false,
            active: false,
            predict: true,
            rotary: [[0.0, 1.0]; 64],
            rotary_frequencies,
            profile: super::metrics::Profile::new(),
            batch,
        })
    }
    // ------------------------=
    // FUNC: reset
    // DESC: Starts a new sequence without clearing or reallocating a gigabyte-scale cache.
    // ------------------=
    pub fn reset(&mut self) {
        if let Some(batch)=self.batch.as_mut(){batch.count=0;}
        if self.capacity == CONTEXT { super::workers::discard(); }
        self.position = 0;
        self.active = false;
        self.cancelled = false;
    }
    // ------------------------=
    // FUNC: rewind_prefix
    // DESC: Drops an interrupted turn while retaining only previously committed KV positions.
    // ------------------=
    pub fn rewind_prefix(&mut self, position: usize) {
        if let Some(batch)=self.batch.as_mut(){batch.count=0;}
        if self.capacity == CONTEXT { super::workers::discard(); }
        self.position = self.position.min(position);
        self.active = false;
        self.cancelled = false;
    }
    // ------------------------=
    // FUNC: cancel
    // DESC: Cancels the next bounded work slice without performing further tensor work.
    // ------------------=
    pub fn cancel(&mut self) {
        if self.capacity == CONTEXT { super::workers::discard(); }
        self.cancelled = true;
    }

    // ------------------------=
    // FUNC: acceptance_logits
    // DESC: Exposes completed logits only to host qualification against an independent implementation.
    // ------------------=
    #[cfg(not(target_os="none"))]
    pub fn acceptance_logits(&self)->&[f32] {self.logits}
    // ------------------------=
    // FUNC: constrained_token
    // DESC: Chooses the highest-scoring permitted token from existing logits without repeating inference.
    // ------------------=
    pub fn constrained_token(&self, mut permitted: impl FnMut(u32) -> bool) -> Option<u32> {
        let mut best = None;
        let mut score = f32::NEG_INFINITY;
        for (index, value) in self.logits[..self.weights.vocabulary].iter().enumerate() {
            if value.is_finite() && *value > score && permitted(index as u32) {
                best = Some(index as u32);
                score = *value;
            }
        }
        best
    }
    // ------------------------=
    // FUNC: resume_prefix
    // DESC: Discards an unfinished token while retaining only fully computed KV positions.
    // ------------------=
    pub fn resume_prefix(&mut self) -> usize {
        if let Some(batch)=self.batch.as_mut(){batch.count=0;}
        if self.capacity == CONTEXT { super::workers::discard(); }
        self.active = false;
        self.cancelled = false;
        self.position
    }
    // ------------------------=
    // FUNC: begin
    // DESC: Embeds one input token and schedules its forward pass.
    // ------------------=
    pub fn begin(&mut self, token: u32) -> Result<Progress, Error> {
        self.begin_with_prediction(token, true)
    }
    // ------------------------=
    // FUNC: begin_with_prediction
    // DESC: Skips vocabulary projection for intermediate prompt tokens while preserving identical KV state.
    // ------------------=
    pub fn begin_with_prediction(&mut self, token: u32, predict: bool) -> Result<Progress, Error> {
        if self.active || token as usize >= self.weights.vocabulary {
            return Err(Error::Format);
        }
        if self.position >= self.capacity {
            return Ok(Progress::ContextFull);
        }
        quant::row(self.weights.embedding, token as usize, self.x)?;
        // Every layer and Q/K head uses the same angles at this position.
        // Compute 64 pairs once, rather than 92,160 soft-float trig calls.
        for (i, pair) in self.rotary.iter_mut().enumerate() {
            let angle = if self.weights.hermes || self.weights.ministral || self.weights.coder {
                self.position as f32 * self.rotary_frequencies[i]
            } else {
                self.position as f32 / libm::powf(1_000_000.0, i as f32 / 64.0)
            };
            *pair = [libm::sinf(angle), libm::cosf(angle)];
        }
        self.layer = 0;
        self.phase = 0;
        self.cursor = 0;
        self.active = true;
        self.predict = predict;
        Ok(Progress::Working)
    }
    // ------------------------=
    // FUNC: step
    // DESC: Executes one bounded ordinary phase or Qwen prompt tile before returning to the service pump.
    // ------------------=
    pub fn step(&mut self) -> Result<Progress, Error> {
        let phase = self.phase as usize;
        let started = super::workers::clock_ns();
        let result = self.step_inner();
        self.profile
            .record(phase, super::workers::clock_ns().saturating_sub(started));
        result
    }
    // ------------------------=
    // FUNC: step_inner
    // DESC: Executes the existing bounded phase without changing numerical work or scheduling.
    // ------------------=
    fn step_inner(&mut self) -> Result<Progress, Error> {
        if self.cancelled {
            self.active = false;
            return Ok(Progress::Cancelled);
        }
        if !self.active {
            return Ok(Progress::Idle);
        }
        if let Some(batch) = self.batch.as_mut().filter(|batch|batch.count != 0) {
            if batch.step(&self.weights, self.kv, self.capacity, self.position)? {
                self.position += batch.count;
                batch.count=0;
                self.active = false;
                return Ok(Progress::Prefilled);
            }
            return Ok(Progress::Working);
        }
        let layer = self.weights.layers[self.layer.min(self.weights.layer_count - 1)];
        match self.phase {
            0 => {
                rms_epsilon(
                    self.x,
                    self.normalized,
                    layer.norm,
                    if self.weights.ministral || self.weights.hermes {
                        1e-5
                    } else {
                        1e-6
                    },
                )?;
                self.phase = 1;
            }
            1 => {
                if mat_rows(self.capacity == CONTEXT, self.weights.coder, layer.q, self.normalized, self.q, self.row, &mut self.cursor)? {
                    if let Some(biases)=layer.biases { projection_bias(self.q,biases[0],self.row)?; }
                    self.phase = 2;
                }
            }
            2 => {
                if mat_rows(self.capacity == CONTEXT, self.weights.coder, layer.k, self.normalized, self.k, self.row, &mut self.cursor)? {
                    if let Some(biases)=layer.biases { projection_bias(self.k,biases[1],self.row)?; }
                    self.phase = 3;
                }
            }
            3 => {
                if mat_rows(self.capacity == CONTEXT, self.weights.coder, layer.v, self.normalized, self.v, self.row, &mut self.cursor)? {
                    if let Some(biases)=layer.biases { projection_bias(self.v,biases[2],self.row)?; }
                    self.phase = 4;
                }
            }
            4 => {
                if self.weights.ministral || self.weights.hermes {
                    adjacent_rope(self.q, &self.rotary);
                    adjacent_rope(self.k, &self.rotary);
                }
                if self.weights.coder {
                    neox_rope(self.q,&self.rotary);neox_rope(self.k,&self.rotary);
                }
                let width=self.weights.kv_width;
                let offset = (self.layer * self.capacity + self.position) * width * 2;
                self.kv[offset..offset + width].copy_from_slice(self.k);
                self.kv[offset + width..offset + width * 2].copy_from_slice(self.v);
                self.phase = 5;
            }
            5 => {
                if self.weights.coder && self.position>=32 && super::workers::online()>1 {
                    let end=(self.cursor+6).min(self.weights.heads);
                    attend_coder_batch(self.q,
                        &self.kv[self.layer*self.capacity*self.weights.kv_width*2..],
                        self.attention,self.position,self.cursor,end,self.weights.kv_width);
                    self.cursor=end;
                    if self.cursor==self.weights.heads {self.cursor=0;self.phase=6;}
                    return Ok(Progress::Working);
                }
                attend_grouped(
                    self.q,
                    &self.kv[self.layer * self.capacity * self.weights.kv_width * 2..],
                    self.scores,
                    self.attention,
                    0,
                    self.position,
                    self.cursor,
                    self.weights.kv_width,
                );
                self.cursor += 1;
                if self.cursor == self.weights.heads {
                    self.cursor = 0;
                    self.phase = 6;
                }
            }
            6 => {
                if mat_rows(
                    self.capacity == CONTEXT, self.weights.coder,
                    layer.attention,
                    self.attention,
                    self.normalized,
                    self.row,
                    &mut self.cursor,
                )? {
                    self.phase = 7;
                }
            }
            7 => {
                residual_add(self.x, self.normalized);
                rms_epsilon(
                    self.x,
                    self.normalized,
                    layer.ffn_norm,
                    if self.weights.ministral || self.weights.hermes {
                        1e-5
                    } else {
                        1e-6
                    },
                )?;
                self.phase = 8;
            }
            8 => {
                if mat_rows(
                    self.capacity == CONTEXT, self.weights.coder,
                    layer.gate,
                    self.normalized,
                    self.gate,
                    self.row,
                    &mut self.cursor,
                )? {
                    self.phase = 9;
                }
            }
            9 => {
                if mat_rows(
                    self.capacity == CONTEXT, self.weights.coder,
                    layer.up,
                    self.normalized,
                    self.up,
                    self.row,
                    &mut self.cursor,
                )? {
                    self.phase = 10;
                }
            }
            10 => {
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    extern "C" {
                        fn infinity_swiglu(gate: *mut f32, up: *const f32, count: usize);
                    }
                    infinity_swiglu(
                        self.gate.as_mut_ptr(),
                        self.up.as_ptr(),
                        self.weights.hidden,
                    );
                }
                #[cfg(not(target_arch = "aarch64"))]
                for i in 0..self.weights.hidden {
                    self.gate[i] = self.up[i] * self.gate[i] / (1.0 + libm::expf(-self.gate[i]));
                }
                self.phase = 11;
            }
            11 => {
                if mat_rows(
                    self.capacity == CONTEXT, self.weights.coder,
                    layer.down,
                    self.gate,
                    self.normalized,
                    self.row,
                    &mut self.cursor,
                )? {
                    self.phase = 12;
                }
            }
            12 => {
                residual_add(self.x, self.normalized);
                self.layer += 1;
                if self.layer == self.weights.layer_count {
                    if !self.predict {
                        self.position += 1;
                        self.active = false;
                        return Ok(Progress::Prefilled);
                    }
                    rms_epsilon(
                        self.x,
                        self.normalized,
                        self.weights.norm,
                        if self.weights.ministral || self.weights.hermes {
                            1e-5
                        } else {
                            1e-6
                        },
                    )?;
                    self.phase = 13;
                } else {
                    self.phase = 0;
                }
            }
            13 => {
                if mat_rows(
                    self.capacity == CONTEXT, self.weights.coder,
                    self.weights.output,
                    self.normalized,
                    self.logits,
                    self.row,
                    &mut self.cursor,
                )? {
                    // Temperature-zero sampling is deterministic and has no RNG dependency.
                    let mut best = 0;
                    for i in 0..self.weights.vocabulary {
                        if !self.logits[i].is_finite() {
                            self.active = false;
                            return Err(Error::Format);
                        }
                        if self.logits[i] > self.logits[best] {
                            best = i;
                        }
                    }
                    self.position += 1;
                    self.active = false;
                    return Ok(Progress::Token(best as u32));
                }
            }
            _ => return Err(Error::Format),
        }
        Ok(Progress::Working)
    }
}

impl Engine<'_, '_> {
    // ------------------------=
    // FUNC: begin_prefill
    // DESC: Reuses each Qwen coding weight tile across up to eight causal prompt positions; ordinary decoding and Hermes retain their original path.
    // ------------------=
    pub fn begin_prefill(&mut self, tokens: &[u32]) -> Result<usize, Error> {
        if !self.weights.coder || tokens.len() < 2 { return Ok(0); }
        if self.active || self.cancelled { return Err(Error::Unsupported); }
        let count = tokens.len().min(prefill::TOKENS).min(self.capacity.saturating_sub(self.position));
        if count < 2 { return Ok(0); }
        self.batch.as_mut().ok_or(Error::Format)?.begin(&self.weights, &tokens[..count], self.position, &self.rotary_frequencies)?;
        self.active = true;
        Ok(count)
    }
    // ------------------------=
    // FUNC: committed_prefix
    // DESC: Reports only fully committed KV positions, excluding an in-flight prompt batch.
    // ------------------=
    pub fn committed_prefix(&self) -> usize { self.position }
}
// ------------------------=
// FUNC: mat_rows
// DESC: Computes an eight-row slice without allocating or retaining dequantized matrices.
// ------------------=
fn mat_rows(
    _shared_workers: bool,
    _assist: bool,
    t: Tensor<'_>,
    input: &[f32],
    output: &mut [f32],
    scratch: &mut [f32],
    cursor: &mut usize,
) -> Result<bool, Error> {
    let width = t.dimensions[0];
    if input.len() != width || output.len() != t.dimensions[1] || scratch.len() < width {
        return Err(Error::Format);
    }
    let end = (*cursor + 8).min(output.len());
    #[cfg(target_arch = "aarch64")]
    // SAFETY: the sole service-owned engine retains its weights until Drop drains APs.
    if _shared_workers {
        if let Some(done) = unsafe { super::workers::transformer_rows(t.kind, t.data, input, output, cursor, _assist, scratch) } { return Ok(done); }
    }
    #[cfg(target_arch = "aarch64")]
    if t.kind == 12 || t.kind == 14 {
        unsafe {
            extern "C" {
                fn infinity_qwen_dot_rows_cached(
                    kind: u32,
                    data: *const u8,
                    input: *const f32,
                    width: usize,
                    rows: usize,
                    output: *mut f32,
                    scratch: *mut f32,
                    refresh: i32,
                );
            }
            let block_size = if t.kind == 12 { 144 } else { 210 };
            infinity_qwen_dot_rows_cached(
                t.kind,
                t.data.as_ptr().add(*cursor * (width / 256) * block_size),
                input.as_ptr(),
                width,
                end - *cursor,
                output.as_mut_ptr().add(*cursor),
                scratch.as_mut_ptr(),
                i32::from(*cursor == 0),
            );
        }
        *cursor = end;
        if end == output.len() {
            *cursor = 0;
            return Ok(true);
        }
        return Ok(false);
    }
    for at in *cursor..end {
        #[cfg(all(target_arch = "aarch64", target_os = "none"))]
        if t.kind == 12 || t.kind == 14 {
            let block_size = if t.kind == 12 { 144 } else { 210 };
            unsafe {
                extern "C" {
                    fn infinity_qwen_dot(
                        kind: u32,
                        data: *const u8,
                        input: *const f32,
                        width: usize,
                        output: *mut f32,
                    );
                }
                // Protect this row's FP registers from firmware IRQ handlers;
                // the surrounding kernel retains its pointer-only soft-float ABI.
                let saved: u64;
                let level: u64;
                let mut control: u64;
                core::arch::asm!("mrs {0}, daif","msr daifset, #2","mrs {1}, CurrentEL",out(reg)saved,out(reg)level);
                if level == 4 {
                    core::arch::asm!("mrs {0}, cpacr_el1",out(reg)control);
                    control |= 3 << 20;
                    core::arch::asm!("msr cpacr_el1, {0}","isb",in(reg)control);
                } else if level == 8 {
                    core::arch::asm!("mrs {0}, cptr_el2",out(reg)control);
                    control &= !(1 << 10);
                    core::arch::asm!("msr cptr_el2, {0}","isb",in(reg)control);
                }
                infinity_qwen_dot(
                    t.kind,
                    t.data.as_ptr().add(at * (width / 256) * block_size),
                    input.as_ptr(),
                    width,
                    &mut output[at],
                );
                core::arch::asm!("msr daif, {0}",in(reg)saved);
            }
            continue;
        }
        quant::row(t, at, &mut scratch[..width])?;
        let mut sums = [0f32; 4];
        for i in (0..width).step_by(4) {
            for j in 0..4 {
                sums[j] += scratch[i + j] * input[i + j];
            }
        }
        output[at] = (sums[0] + sums[1]) + (sums[2] + sums[3]);
    }
    *cursor = end;
    if end == output.len() {
        *cursor = 0;
        Ok(true)
    } else {
        Ok(false)
    }
}
// ------------------------=
// FUNC: rms
// DESC: Applies epsilon-stabilized RMS normalization and learned scale.
// ------------------=
fn rms(input: &[f32], output: &mut [f32], weights: Tensor<'_>) -> Result<(), Error> {
    rms_epsilon(input, output, weights, 1e-6)
}
// ------------------------=
// FUNC: rms_epsilon
// DESC: Applies the model-specific RMS stability constant.
// ------------------=
fn rms_epsilon(
    input: &[f32],
    output: &mut [f32],
    weights: Tensor<'_>,
    epsilon: f32,
) -> Result<(), Error> {
    if input.len() != output.len() || input.is_empty() { return Err(Error::Format); }
    quant::row(weights, 0, output)?;
    #[cfg(target_arch = "aarch64")]
    unsafe {
        infinity_transformer_rms(input.as_ptr(), output.as_mut_ptr(), input.len(), &epsilon);
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
    let scale =
        1.0 / libm::sqrtf(input.iter().map(|v| v * v).sum::<f32>() / input.len() as f32 + epsilon);
    for (value, x) in output.iter_mut().zip(input) {
        *value *= *x * scale;
    }
    }
    Ok(())
}
// ------------------------=
// FUNC: residual_add
// DESC: Preserves the bounded residual phase while avoiding soft-float scalar additions on ARM.
// ------------------=
fn residual_add(values: &mut [f32], residual: &[f32]) {
    assert_eq!(values.len(), residual.len());
    #[cfg(target_arch = "aarch64")]
    unsafe {
        infinity_transformer_residual(values.as_mut_ptr(), residual.as_ptr(), values.len());
    }
    #[cfg(not(target_arch = "aarch64"))]
    for (value, addition) in values.iter_mut().zip(residual) { *value += *addition; }
}
// ------------------------=
// FUNC: attend
// DESC: Computes one causal grouped-query attention head against initialized KV positions only.
// ------------------=
fn attend(query:&[f32],kv:&[f32],scores:&mut[f32],output:&mut[f32],layer:usize,position:usize,head:usize) {
    attend_grouped(query,kv,scores,output,layer,position,head,KV_WIDTH);
}
// ------------------------=
// FUNC: attend_grouped
// DESC: Uses the model's actual KV grouping and stride with the shared bounded causal-attention kernels.
// ------------------=
fn attend_grouped(
    query: &[f32],
    kv: &[f32],
    scores: &mut [f32],
    output: &mut [f32],
    layer: usize,
    position: usize,
    head: usize,
    kv_width:usize,
) {
    let q = &query[head * 128..head * 128 + 128];
    let kv_head = head / (query.len() / kv_width);
    let base = layer * CONTEXT * kv_width * 2 + kv_head * 128;
    attend_head(q,&kv[base..],scores,&mut output[head*128..head*128+128],position,kv_width);
}

// ------------------------=
// FUNC: attend_coder_batch
// DESC: Joins at most six independent coding-model heads on the existing bounded LLM pool, with disjoint outputs and no pending matrix or speech-policy changes.
// ------------------=
fn attend_coder_batch(query:&[f32],kv:&[f32],output:&mut [f32],position:usize,start:usize,end:usize,kv_width:usize) {
    use core::sync::atomic::{AtomicUsize,Ordering};
    struct Heads<'a> {
        query:&'a [f32],kv:&'a [f32],output:*mut f32,
        next:AtomicUsize,end:usize,position:usize,kv_width:usize,
    }
    // ------------------------=
    // FUNC: head_task
    // DESC: Claims unique head indices and keeps its temporary score buffer private until the joined callback returns.
    // ------------------=
    unsafe extern "C" fn head_task(context:*mut core::ffi::c_void) {
        let job=&*(context as *const Heads<'_>);
        let mut scores=[0.0f32;CONTEXT];
        loop {
            let head=job.next.fetch_add(1,Ordering::Relaxed);
            if head>=job.end {return;}
            let base=head/(job.query.len()/job.kv_width)*128;
            let out=core::slice::from_raw_parts_mut(job.output.add(head*128),128);
            attend_head(&job.query[head*128..head*128+128],&job.kv[base..],&mut scores,out,job.position,job.kv_width);
        }
    }
    assert!(start<end && end-start<=6 && end*128<=query.len() && end*128<=output.len() && position<CONTEXT);
    // For short prefixes, the six heads take less work than waking and joining helpers.
    if position < 128 {
        let mut scores = [0.0; 128];
        for head in start..end {
            let offset = head / (query.len() / kv_width) * 128;
            attend_head(&query[head*128..(head+1)*128], &kv[offset..], &mut scores,
                &mut output[head*128..(head+1)*128], position, kv_width);
        }
        return;
    }
    let mut job=Heads{query,kv,output:output.as_mut_ptr(),next:AtomicUsize::new(start),end,position,kv_width};
    // Matrix phases have already joined before attention starts. The pool joins
    // every callback before returning; no pointer survives this stack frame.
    unsafe {super::workers::bonsai_parallel(head_task,(&mut job as *mut Heads<'_>).cast());}
}

// ------------------------=
// FUNC: attend_head
// DESC: Computes one causal head using private scores and an exclusive output slice with the established numerical order.
// ------------------=
fn attend_head(q:&[f32],kv:&[f32],scores:&mut [f32],out:&mut [f32],position:usize,kv_width:usize) {
    let base=0;
    let mut max = f32::NEG_INFINITY;
    #[cfg(target_arch = "aarch64")]
    {
        // Validate the last causal value before crossing the pointer-only ABI.
        // One head remains one cooperative step; no allocation or history reset.
        let causal = &kv[base..base + position * kv_width * 2 + kv_width + 128];
        let scores = &mut scores[..=position];
        unsafe {
            extern "C" {
                fn infinity_attention_scores(
                    query: *const f32,
                    keys: *const f32,
                    count: usize,
                    stride: usize,
                    scores: *mut f32,
                    maximum: *mut f32,
                );
            }
            infinity_attention_scores(
                q.as_ptr(),
                causal.as_ptr(),
                scores.len(),
                kv_width * 2,
                scores.as_mut_ptr(),
                &mut max,
            );
        }
    }
    #[cfg(not(target_arch = "aarch64"))]
    for time in 0..=position {
        let start = base + time * kv_width * 2;
        scores[time] = q
            .iter()
            .zip(&kv[start..start + 128])
            .map(|(a, b)| a * b)
            .sum::<f32>()
            * 0.08838834764831845;
        max = max.max(scores[time]);
    }
    let mut sum = 0f32;
    #[cfg(target_arch = "aarch64")]
    unsafe {
        extern "C" {
            fn infinity_attention_softmax(scores: *mut f32, maximum: *const f32,
                count: usize, sum: *mut f32);
        }
        infinity_attention_softmax(scores.as_mut_ptr(), &max, position + 1, &mut sum);
    }
    #[cfg(not(target_arch = "aarch64"))]
    for score in &mut scores[..=position] {
        *score = libm::expf(*score - max);
        sum += *score;
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        extern "C" {
            fn infinity_attention_values(
                values: *const f32,
                scores: *const f32,
                sum: *const f32,
                count: usize,
                stride: usize,
                output: *mut f32,
            );
        }
        infinity_attention_values(
            kv.as_ptr().add(base + kv_width),
            scores.as_ptr(),
            &sum,
            position + 1,
            kv_width * 2,
            out.as_mut_ptr(),
        );
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        out.fill(0.0);
        for time in 0..=position {
            let start = base + time * kv_width * 2 + kv_width;
            let weight = scores[time] / sum;
            for i in 0..128 {
                out[i] += weight * kv[start + i];
            }
        }
    }
}

#[cfg(test)]
mod attention_tests {
    use super::*;
    // ------------------------=
    // FUNC: coding_head_batches_preserve_causal_outputs
    // DESC: Compares bounded coding batches against individual heads at both supported KV geometries, including partial tails and untouched output guards.
    // ------------------=
    #[test]
    fn coding_head_batches_preserve_causal_outputs() {
        for (heads,kv_width) in [(12,256),(28,512)] {
            let mut kv=vec![0.0;CONTEXT*kv_width*2];
            for (index,value) in kv.iter_mut().enumerate(){*value=((index*17%251) as f32-125.0)/127.0;}
            let query:Vec<f32>=(0..heads*128).map(|i|((i*31%127) as f32-63.0)/63.0).collect();
            for position in [0,31,32,255,1023,4095] {
                for start in [0,6,heads-2] {
                    let end=(start+6).min(heads);
                    let mut expected=vec![12345.0;heads*128+1];let mut actual=expected.clone();
                    let mut scores=vec![0.0;CONTEXT];
                    for head in start..end {attend_grouped(&query,&kv,&mut scores,&mut expected,0,position,head,kv_width);}
                    attend_coder_batch(&query,&kv,&mut actual,position,start,end,kv_width);
                    for (a,b) in actual.iter().zip(&expected){assert_eq!(a.to_bits(),b.to_bits());}
                }
            }
        }
    }
    // ------------------------=
    // FUNC: reference
    // DESC: Retains the original scalar causal attention as an independent numerical oracle.
    // ------------------=
    fn reference(query: &[f32], kv: &[f32], position: usize, head: usize) -> [f32; 128] {
        let base = CONTEXT * KV_WIDTH * 2 + head / (query.len() / KV_WIDTH) * 128;
        let q = &query[head * 128..head * 128 + 128];
        let mut scores = vec![0.0f32; position + 1];
        let mut maximum = f32::NEG_INFINITY;
        for time in 0..=position {
            let start = base + time * KV_WIDTH * 2;
            scores[time] = q
                .iter()
                .zip(&kv[start..start + 128])
                .map(|(a, b)| a * b)
                .sum::<f32>()
                * 0.08838834764831845;
            maximum = maximum.max(scores[time]);
        }
        let mut sum = 0.0;
        for score in &mut scores {
            *score = libm::expf(*score - maximum);
            sum += *score;
        }
        let mut output = [0.0; 128];
        for time in 0..=position {
            let start = base + time * KV_WIDTH * 2 + KV_WIDTH;
            let weight = scores[time] / sum;
            for i in 0..128 {
                output[i] += weight * kv[start + i];
            }
        }
        output
    }
    // ------------------------=
    // FUNC: causal_attention_preserves_bits_and_head_boundaries
    // DESC: Checks real head mapping, long context, causal reads and exact output against the old arithmetic.
    // ------------------=
    #[test]
    fn causal_attention_preserves_bits_and_head_boundaries() {
        let mut kv = vec![0.0; 2 * CONTEXT * KV_WIDTH * 2];
        for (i, value) in kv.iter_mut().enumerate() {
            *value = ((i * 17 % 251) as f32 - 125.0) / 127.0;
        }
        for heads in [24, 32] {
            let query: Vec<f32> = (0..heads * 128)
                .map(|i| ((i * 31 % 127) as f32 - 63.0) / 63.0)
                .collect();
            for position in [0, 1, 2, 3, 4, 6, 7, 31, 255, 1023, 4095] {
                for head in [0, heads / 2, heads - 1] {
                    let expected = reference(&query, &kv, position, head);
                    let mut output = vec![12345.0; query.len()];
                    let mut scores = vec![f32::NAN; CONTEXT];
                    // The input ends exactly at the last initialized value head.
                    let end = CONTEXT * KV_WIDTH * 2
                        + position * KV_WIDTH * 2
                        + KV_WIDTH
                        + head / (query.len() / KV_WIDTH) * 128
                        + 128;
                    attend(
                        &query,
                        &kv[..end],
                        &mut scores,
                        &mut output,
                        1,
                        position,
                        head,
                    );
                    for (actual, expected) in
                        output[head * 128..head * 128 + 128].iter().zip(expected)
                    {
                        assert_eq!(actual.to_bits(), expected.to_bits());
                    }
                    assert!(output[..head * 128].iter().all(|v| *v == 12345.0));
                    assert!(output[head * 128 + 128..].iter().all(|v| *v == 12345.0));
                    assert!(scores[position + 1..].iter().all(|v| v.is_nan()));
                }
            }
        }
    }
}

// ------------------------=
// FUNC: rotary_frequency
// DESC: Computes pinned Qwen or Ministral YaRN frequencies; 4K positions need no temperature scaling.
// ------------------=
pub fn rotary_frequency(index: usize, ministral: bool) -> f32 {
    let inverse = 1.0 / libm::powf(1_000_000.0, index as f32 / 64.0);
    if !ministral {
        return inverse;
    }
    let correction = |rotations: f32| {
        128.0 * libm::logf(16384.0 / (rotations * 2.0 * core::f32::consts::PI))
            / (2.0 * libm::logf(1_000_000.0))
    };
    let low = libm::floorf(correction(32.0)).max(0.0);
    let high = libm::ceilf(correction(1.0)).min(127.0);
    let ramp = ((index as f32 - low) / (high - low)).clamp(0.0, 1.0);
    inverse * ((1.0 - ramp) + ramp / 16.0)
}
// ------------------------=
// FUNC: adjacent_rope
// DESC: Rotates adjacent pairs matching the pinned GGUF's permuted Ministral Q/K tensors.
// ------------------=
fn adjacent_rope(values: &mut [f32], rotary: &[[f32; 2]; 64]) {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        let count = values.len() / 128 * 128;
        infinity_transformer_rope(values.as_mut_ptr(), count, rotary.as_ptr().cast());
    }
    #[cfg(not(target_arch = "aarch64"))]
    for head in values.chunks_exact_mut(128) {
        for (i, &[s, c]) in rotary.iter().enumerate() {
            let (a, b) = (head[2 * i], head[2 * i + 1]);
            head[2 * i] = a * c - b * s;
            head[2 * i + 1] = a * s + b * c;
        }
    }
}

#[cfg(all(test, target_arch = "aarch64"))]
mod activation_tests {
    use super::*;
    // ------------------------=
    // FUNC: assert_same_float
    // DESC: Requires identical numerical results while treating NaN payload transport as nonsemantic.
    // ------------------=
    fn assert_same_float(actual: f32, expected: f32) {
        if expected.is_nan() { assert!(actual.is_nan()); }
        else { assert_eq!(actual.to_bits(), expected.to_bits()); }
    }
    // ------------------------=
    // FUNC: native_transformer_rms_preserves_bits_and_bounds
    // DESC: Checks serial reduction, scale order, exceptional values and four-byte-aligned output tails.
    // ------------------=
    #[test]
    fn native_transformer_rms_preserves_bits_and_bounds() {
        for count in [1, 7, 128, 3072, 4096] {
            for special in [0.0, -0.0, f32::from_bits(1), f32::MIN_POSITIVE,
                1.0e-12, 1.0e12, f32::INFINITY, f32::NAN] {
                let mut input: Vec<f32> = (0..count).map(|i| (i as i32 % 113 - 56) as f32 / 53.0).collect();
                input[count / 2] = special;
                for epsilon in [1e-6f32, 1e-5] {
                    let weights: Vec<f32> = (0..count).map(|i| (i as i32 % 89 - 44) as f32 / 41.0).collect();
                    let scale = 1.0 / libm::sqrtf(input.iter().map(|v| v*v).sum::<f32>() / count as f32 + epsilon);
                    let expected: Vec<f32> = weights.iter().zip(&input).map(|(w,x)| *w * (*x * scale)).collect();
                    let mut actual = vec![12345.0; count + 2];
                    actual[1..=count].copy_from_slice(&weights);
                    unsafe {
                        infinity_transformer_rms(input.as_ptr(), actual[1..].as_mut_ptr(), count, &epsilon);
                    }
                    assert_eq!((actual[0], actual[count+1]), (12345.0, 12345.0));
                    for (a,e) in actual[1..=count].iter().zip(expected) { assert_same_float(*a,e); }
                }
            }
        }
    }
    // ------------------------=
    // FUNC: native_transformer_residual_and_rope_preserve_bits
    // DESC: Exercises native production wrappers at both model geometries and unaligned slices without touching guards.
    // ------------------=
    #[test]
    fn native_transformer_residual_and_rope_preserve_bits() {
        for count in [0, 128, 1024, 3072, 4096] {
            let mut values: Vec<f32> = (0..count+2).map(|i| (i as i32 % 127 - 63) as f32 / 31.0).collect();
            let additions: Vec<f32> = (0..count).map(|i| (i as i32 % 61 - 30) as f32 / 41.0).collect();
            let mut expected = values.clone();
            for (v,a) in expected[1..=count].iter_mut().zip(&additions) { *v += *a; }
            residual_add(&mut values[1..=count], &additions);
            for (a,e) in values.iter().zip(&expected) { assert_same_float(*a,*e); }
            for position in [0, 1, 127, 4095] {
                let mut table = [[0.0; 2]; 64];
                for (i,pair) in table.iter_mut().enumerate() {
                    let angle = position as f32 * hermes::rotary_frequency(i);
                    *pair = [libm::sinf(angle),libm::cosf(angle)];
                }
                let mut expected = values.clone();
                for head in expected[1..=count].chunks_exact_mut(128) {
                    for (i,&[s,c]) in table.iter().enumerate() {
                        let (a,b)=(head[2*i],head[2*i+1]);
                        head[2*i]=a*c-b*s;head[2*i+1]=a*s+b*c;
                    }
                }
                adjacent_rope(&mut values[1..=count], &table);
                for (a,e) in values.iter().zip(expected) { assert_same_float(*a,e); }
            }
        }
    }
    // ------------------------=
    // FUNC: native_attention_softmax_preserves_bits
    // DESC: Compares every probability numerator and serial sum against libm, covering causal lengths, underflow and untouched tail storage.
    // ------------------=
    #[test]
    fn native_attention_softmax_preserves_bits() {
        let mut inputs: Vec<f32> = (-24000..=0).map(|i| i as f32 / 200.0).collect();
        inputs.extend([0.0, -0.0, -f32::MIN_POSITIVE, -f32::from_bits(1),
            -f32::MAX, f32::NEG_INFINITY, f32::INFINITY, f32::NAN]);
        let mut seed = 17u32;
        for _ in 0..65536 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let value = -f32::from_bits(seed & 0x7fff_ffff);
            if value.is_finite() { inputs.push(value); }
        }
        for maximum in [0.0, 12.125, -23.875, f32::MIN_POSITIVE, f32::from_bits(1),
            -f32::from_bits(1), f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
          for count in [0, 1, 2, 32, 256, 1024, 4096] {
            for chunk in inputs.chunks(count.max(1)) {
                let count = count.min(chunk.len());
                let mut actual = chunk[..count].to_vec();
                actual.push(12345.0);
                let expected: Vec<f32> = chunk[..count].iter().map(|score|libm::expf(*score-maximum)).collect();
                let mut expected_sum = 0.0f32;
                for value in &expected { expected_sum += *value; }
                let mut sum = f32::NAN;
                unsafe {
                    extern "C" {
                        fn infinity_attention_softmax(scores: *mut f32, maximum: *const f32,
                            count: usize, sum: *mut f32);
                    }
                    infinity_attention_softmax(actual.as_mut_ptr(), &maximum, count, &mut sum);
                }
                assert_eq!(actual[count], 12345.0);
                assert_same_float(sum, expected_sum);
                for (actual, expected) in actual[..count].iter().zip(expected) {
                    assert_same_float(*actual, expected);
                }
            }
          }
        }
    }
    // ------------------------=
    // FUNC: native_swiglu_matches_reference
    // DESC: Compares native activation against the previous scalar libm path across saturation and normal ranges.
    // ------------------=
    #[test]
    fn native_swiglu_matches_reference() {
        let mut gate: Vec<f32> = (-24000..=24000).map(|i| i as f32 / 200.0).collect();
        let up: Vec<f32> = (0..gate.len())
            .map(|i| (i as i32 % 137 - 68) as f32 / 7.0)
            .collect();
        let expected: Vec<f32> = gate
            .iter()
            .zip(&up)
            .map(|(g, u)| u * g / (1.0 + libm::expf(-g)))
            .collect();
        unsafe {
            extern "C" {
                fn infinity_swiglu(gate: *mut f32, up: *const f32, count: usize);
            }
            infinity_swiglu(gate.as_mut_ptr(), up.as_ptr(), gate.len());
        }
        for (actual, expected) in gate.iter().zip(expected) {
            assert!(actual.is_finite());
            assert!((*actual - expected).abs() <= 2e-6 * expected.abs().max(1e-30));
        }
    }
}

// ------------------------=
// FUNC: projection_bias
// DESC: Adds a validated Qwen2 bias with existing native residual arithmetic and caller-owned scratch.
// ------------------=
fn projection_bias(values:&mut[f32],bias:Tensor<'_>,scratch:&mut[f32])->Result<(),Error> {
    quant::row(bias,0,&mut scratch[..values.len()])?;
    residual_add(values,&scratch[..values.len()]);Ok(())
}
// ------------------------=
// FUNC: neox_rope
// DESC: Rotates split head halves in Qwen2 order without changing Hermes' adjacent-pair convention.
// ------------------=
fn neox_rope(values:&mut[f32],rotary:&[[f32;2];64]) {
    #[cfg(target_arch="aarch64")]
    unsafe {
        extern "C" {fn infinity_transformer_rope_neox(values:*mut f32,count:usize,rotary:*const f32);}
        infinity_transformer_rope_neox(values.as_mut_ptr(),values.len(),rotary.as_ptr().cast());
    }
    #[cfg(not(target_arch="aarch64"))]
    for head in values.chunks_exact_mut(128) {
        for (i,&[s,c]) in rotary.iter().enumerate() {
            let (a,b)=(head[i],head[i+64]);head[i]=a*c-b*s;head[i+64]=a*s+b*c;
        }
    }
}
