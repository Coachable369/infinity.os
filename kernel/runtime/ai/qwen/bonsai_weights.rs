//! Strict geometry and transform admission for rev839bd570 Bonsai 2 27B PQ2_0.
use super::super::gguf::Reader;
use super::{Error, Model, Tensor, HIDDEN, VOCAB, WIDTH};

#[derive(Clone, Copy)]
pub(super) enum Attention<'a> {
    Full {
        q: Tensor<'a>,
        k: Tensor<'a>,
        v: Tensor<'a>,
        out: Tensor<'a>,
        qn: Tensor<'a>,
        kn: Tensor<'a>,
    },
    Recurrent {
        qkv: Tensor<'a>,
        z: Tensor<'a>,
        alpha: Tensor<'a>,
        beta: Tensor<'a>,
        conv: Tensor<'a>,
        a: Tensor<'a>,
        dt: Tensor<'a>,
        norm: Tensor<'a>,
        out: Tensor<'a>,
    },
}

#[derive(Clone, Copy)]
pub(super) struct Layer<'a> {
    pub norm: Tensor<'a>,
    pub post: Tensor<'a>,
    pub gate: Tensor<'a>,
    pub up: Tensor<'a>,
    pub down: Tensor<'a>,
    pub attention: Attention<'a>,
}

#[derive(Clone, Copy)]
pub(super) struct Weights<'a> {
    pub model: Model<'a>,
    cursors: [usize; 64],
    validated: bool,
    pub embedding: Tensor<'a>,
    pub output: Tensor<'a>,
    pub norm: Tensor<'a>,
    pub signs: [&'a [u8]; 3],
}

// ------------------------=
// FUNC: checked
// DESC: Requires the exact tensor kind, rank, shape and byte length before any unchecked scalar read.
// ------------------=
fn checked(t: Tensor<'_>, width: usize, rows: usize, kind: u32, values: bool) -> Result<Tensor<'_>, Error> {
    let bytes = match kind {
        0 => width * rows * 4,
        30 => width * rows * 2,
        142 => width / 128 * rows * 34,
        _ => return Err(Error::Unsupported),
    };
    if t.dimensions != [width, rows, 1, 1]
        || t.rank != if rows == 1 { 1 } else { 2 }
        || t.kind != kind
        || t.data.len() != bytes
    {
        return Err(Error::Unsupported);
    }
    if kind == 0 && values {
        for i in 0..width * rows {
            if !super::math::scalar(t, i).is_finite() {
                return Err(Error::Format);
            }
        }
    }
    Ok(t)
}

// ------------------------=
// FUNC: array
// DESC: Opens a typed metadata array, checking both its element type and count.
// ------------------=
fn array<'a>(model: Model<'a>, key: &[u8], element: u32, count: u64) -> Result<Reader<'a>, Error> {
    let (kind, mut r) = model.metadata(key)?;
    if kind != 9 || r.u32()? != element || r.u64()? != count {
        return Err(Error::Unsupported);
    }
    Ok(r)
}

// ------------------------=
// FUNC: integer
// DESC: Requires a pinned unsigned integer metadata value.
// ------------------=
fn integer(model: Model<'_>, key: &[u8], expected: u32) -> Result<(), Error> {
    let (kind, mut r) = model.metadata(key)?;
    if kind != 4 || r.u32()? != expected {
        return Err(Error::Unsupported);
    }
    Ok(())
}

// ------------------------=
// FUNC: string
// DESC: Requires a pinned string metadata value.
// ------------------=
fn string(model: Model<'_>, key: &[u8], expected: &[u8]) -> Result<(), Error> {
    let (kind, mut r) = model.metadata(key)?;
    if kind != 8 || r.string()? != expected {
        return Err(Error::Unsupported);
    }
    Ok(())
}

// ------------------------=
// FUNC: named_once
// DESC: Ensures every projection occurs exactly once in the explicit Hadamard weight list.
// ------------------=
fn named_once(mut names: Reader<'_>, name: &[u8]) -> Result<(), Error> {
    let mut matches = 0;
    for _ in 0..401 {
        if names.string()? == name {
            matches += 1;
        }
    }
    if matches == 1 {
        Ok(())
    } else {
        Err(Error::Unsupported)
    }
}

impl<'a> Weights<'a> {
    // ------------------------=
    // FUNC: load
    // DESC: Admits only the pinned text graph and validates all 851 tensor bindings before execution.
    // ------------------=
    pub fn load(model: Model<'a>) -> Result<Self, Error> {
        for (k, v) in [
            (b"general.architecture".as_slice(), b"qwen35".as_slice()),
            (
                b"prism.hadamard.transform",
                b"normalized-sylvester-walsh-hadamard",
            ),
            (b"prism.hadamard.axis", b"input-last-dimension"),
            (b"prism.hadamard.sign_mode", b"explicit"),
        ] {
            string(model, k, v)?;
        }
        for (k, v) in [
            (b"qwen35.block_count".as_slice(), 64),
            (b"qwen35.context_length", 262144),
            (b"qwen35.embedding_length", WIDTH as u32),
            (b"qwen35.feed_forward_length", HIDDEN as u32),
            (b"qwen35.attention.head_count", 24),
            (b"qwen35.attention.head_count_kv", 4),
            (b"qwen35.attention.key_length", 256),
            (b"qwen35.attention.value_length", 256),
            (b"qwen35.ssm.conv_kernel", 4),
            (b"qwen35.ssm.state_size", 128),
            (b"qwen35.ssm.group_count", 16),
            (b"qwen35.ssm.time_step_rank", 48),
            (b"qwen35.ssm.inner_size", 6144),
            (b"qwen35.full_attention_interval", 4),
            (b"qwen35.rope.dimension_count", 64),
            (b"prism.hadamard.version", 1),
            (b"prism.hadamard.block_size", 1024),
        ] {
            integer(model, k, v)?;
        }
        for (k, v) in [
            (b"qwen35.rope.freq_base".as_slice(), 10_000_000f32),
            (b"qwen35.attention.layer_norm_rms_epsilon", 1e-6f32),
        ] {
            let (kind, mut r) = model.metadata(k)?;
            if kind != 6 || r.u32()? != v.to_bits() {
                return Err(Error::Unsupported);
            }
        }
        let mut sections = array(model, b"qwen35.rope.dimension_sections", 5, 4)?;
        for expected in [11, 11, 10, 0] {
            if sections.u32()? != expected {
                return Err(Error::Unsupported);
            }
        }
        let (kind, mut grouped) = model.metadata(b"prism.hadamard.gdn_v_grouped")?;
        if kind != 7 || grouped.take(1)? != [1] {
            return Err(Error::Unsupported);
        }
        // Overrides change the graph despite identical base dimensions; this implementation has no such paths.
        for key in [
            b"qwen35.attention.recurrent_layers".as_slice(),
            b"qwen35.rope.scaling.type",
            b"qwen35.attention.scale",
            b"prism.hadamard.tied_output",
        ] {
            match model.metadata(key) {
                Err(Error::Missing) => {}
                Err(e) => return Err(e),
                Ok(_) => return Err(Error::Unsupported),
            }
        }
        let mut widths = array(model, b"prism.hadamard.sign_widths", 5, 3)?;
        let mut values = array(model, b"prism.hadamard.sign_values", 5, 28672)?;
        let mut signs: [&[u8]; 3] = [&[]; 3];
        for (i, width) in [WIDTH, 6144, HIDDEN].into_iter().enumerate() {
            if widths.u32()? as usize != width {
                return Err(Error::Unsupported);
            }
            signs[i] = values.take(width * 4)?;
            for chunk in signs[i].chunks_exact(4) {
                if !matches!(i32::from_le_bytes(chunk.try_into().unwrap()), -1 | 1) {
                    return Err(Error::Format);
                }
            }
        }
        let mut inverse = array(model, b"prism.hadamard.inverse_weight_names", 8, 1)?;
        if inverse.string()? != b"token_embd.weight" {
            return Err(Error::Unsupported);
        }
        let names = array(model, b"prism.hadamard.weight_names", 8, 401)?;
        let mut result = Self {
            model,
            cursors: [0; 64],
            validated: false,
            signs,
            embedding: checked(model.tensor(b"token_embd.weight")?, WIDTH, VOCAB, 142, true)?,
            output: checked(model.tensor(b"output.weight")?, WIDTH, VOCAB, 142, true)?,
            norm: checked(model.tensor(b"output_norm.weight")?, WIDTH, 1, 0, true)?,
        };
        named_once(names, result.output.name)?;
        for i in 0..64 {
            let mut prefix = [0u8; 7];
            prefix[..4].copy_from_slice(b"blk.");
            let n = if i < 10 { prefix[4] = b'0' + i as u8; 5 }
                else { prefix[4] = b'0' + (i / 10) as u8; prefix[5] = b'0' + (i % 10) as u8; 6 };
            prefix[n] = b'.';
            result.cursors[i] = model.prefix_cursor(&prefix[..n + 1])?;
            let layer = result.layer(i)?;
            for t in [layer.gate, layer.up, layer.down] {
                named_once(names, t.name)?;
            }
            match layer.attention {
                Attention::Full { q, k, v, out, .. } => {
                    for t in [q, k, v, out] {
                        named_once(names, t.name)?;
                    }
                }
                Attention::Recurrent { qkv, z, out, .. } => {
                    for t in [qkv, z, out] {
                        named_once(names, t.name)?;
                    }
                }
            }
        }
        result.validated = true;
        Ok(result)
    }

    // ------------------------=
    // FUNC: layer
    // DESC: Reuses immutable block cursors and admission-time value validation without a large descriptor cache.
    // ------------------=
    pub fn layer(&self, index: usize) -> Result<Layer<'a>, Error> {
        if index >= 64 {
            return Err(Error::Format);
        }
        let find = |suffix: &[u8], width, rows, kind| {
            let mut name = [0u8; 64];
            name[..4].copy_from_slice(b"blk.");
            let mut n = 4;
            if index >= 10 {
                name[n] = b'0' + (index / 10) as u8;
                n += 1;
            }
            name[n] = b'0' + (index % 10) as u8;
            n += 1;
            name[n] = b'.';
            n += 1;
            name[n..n + suffix.len()].copy_from_slice(suffix);
            checked(
                self.model.tensor_from(self.cursors[index], &name[..n + suffix.len()])?,
                width,
                rows,
                kind,
                !self.validated,
            )
        };
        let attention = if index % 4 == 3 {
            Attention::Full {
                q: find(b"attn_q.weight", WIDTH, 12288, 142)?,
                k: find(b"attn_k.weight", WIDTH, 1024, 142)?,
                v: find(b"attn_v.weight", WIDTH, 1024, 142)?,
                out: find(b"attn_output.weight", 6144, WIDTH, 142)?,
                qn: find(b"attn_q_norm.weight", 256, 1, 0)?,
                kn: find(b"attn_k_norm.weight", 256, 1, 0)?,
            }
        } else {
            Attention::Recurrent {
                qkv: find(b"attn_qkv.weight", WIDTH, 10240, 142)?,
                z: find(b"attn_gate.weight", WIDTH, 6144, 142)?,
                alpha: find(b"ssm_alpha.weight", WIDTH, 48, 30)?,
                beta: find(b"ssm_beta.weight", WIDTH, 48, 30)?,
                conv: find(b"ssm_conv1d.weight", 4, 10240, 0)?,
                a: find(b"ssm_a", 48, 1, 0)?,
                dt: find(b"ssm_dt.bias", 48, 1, 0)?,
                norm: find(b"ssm_norm.weight", 128, 1, 0)?,
                out: find(b"ssm_out.weight", 6144, WIDTH, 142)?,
            }
        };
        Ok(Layer {
            attention,
            norm: find(b"attn_norm.weight", WIDTH, 1, 0)?,
            post: find(b"post_attention_norm.weight", WIDTH, 1, 0)?,
            gate: find(b"ffn_gate.weight", WIDTH, HIDDEN, 142)?,
            up: find(b"ffn_up.weight", WIDTH, HIDDEN, 142)?,
            down: find(b"ffn_down.weight", HIDDEN, WIDTH, 142)?,
        })
    }
}
