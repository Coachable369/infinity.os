//! Pinned Qwen2.5-Coder geometries over the shared native transformer.
use super::*;
impl<'a> Weights<'a> {
    // ------------------------=
    // FUNC: load_coder
    // DESC: Admits only the two qualified-candidate Qwen2 coding shapes and resolves their explicit projection biases.
    // ------------------=
    pub fn load_coder(model: Model<'a>) -> Result<Self, Error> {
        let (kind, mut arch) = model.metadata(b"general.architecture")?;
        if kind != 8 || arch.string()? != b"qwen2" { return Err(Error::Unsupported); }
        let (kind, mut width) = model.metadata(b"qwen2.embedding_length")?;
        if kind != 4 { return Err(Error::Format); }
        let (width, hidden, heads, kv_width, vocabulary) = match width.u32()? {
            1536 => (1536, 8960, 12, 256, 151936),
            3584 => (3584, 18944, 28, 512, 152064),
            _ => return Err(Error::Unsupported),
        };
        for (key, expected) in [
            (b"qwen2.block_count".as_slice(), 28),
            (b"qwen2.feed_forward_length", hidden as u32),
            (b"qwen2.attention.head_count", heads as u32),
            (b"qwen2.attention.head_count_kv", (kv_width / 128) as u32),
        ] {
            let (kind, mut value) = model.metadata(key)?;
            if kind != 4 || value.u32()? != expected { return Err(Error::Unsupported); }
        }
        for (key, expected) in [(b"qwen2.rope.freq_base".as_slice(),1_000_000f32),
            (b"qwen2.attention.layer_norm_rms_epsilon",1e-6)] {
            let (kind, mut value) = model.metadata(key)?;
            if kind != 6 || f32::from_bits(value.u32()?) != expected { return Err(Error::Unsupported); }
        }
        let first=coder_layer(model,0,width,hidden,kv_width)?;
        let mut layers=[first;LAYERS];
        for (index,target) in layers.iter_mut().enumerate().skip(1) {
            *target=coder_layer(model,index,width,hidden,kv_width)?;
        }
        Ok(Self { embedding:checked(model.tensor(b"token_embd.weight")?,width,vocabulary)?,
            output:checked(model.tensor(b"output.weight")?,width,vocabulary)?,
            norm:checked(model.tensor(b"output_norm.weight")?,width,1)?, layers,
            ministral:false,hermes:false,coder:true,heads,width,hidden,vocabulary,layer_count:28,kv_width })
    }
}
// ------------------------=
// FUNC: coder_layer
// DESC: Validates each Qwen2 projection and F32 bias before the cooperative engine can access it.
// ------------------=
fn coder_layer(model:Model<'_>,index:usize,width:usize,hidden:usize,kv_width:usize)->Result<Layer<'_>,Error> {
    let find=|suffix:&[u8],columns,rows| {
        let mut name=[0u8;64];name[..4].copy_from_slice(b"blk.");let mut n=4;
        if index>=10 {name[n]=b'0'+(index/10) as u8;n+=1;}
        name[n]=b'0'+(index%10) as u8;n+=1;name[n]=b'.';n+=1;
        name[n..n+suffix.len()].copy_from_slice(suffix);
        checked(model.tensor(&name[..n+suffix.len()])?,columns,rows)
    };
    let q_bias=find(b"attn_q.bias",width,1)?;
    let k_bias=find(b"attn_k.bias",kv_width,1)?;
    let v_bias=find(b"attn_v.bias",kv_width,1)?;
    if [q_bias,k_bias,v_bias].iter().any(|t|t.kind!=0) {return Err(Error::Unsupported);}
    Ok(Layer {norm:find(b"attn_norm.weight",width,1)?,q:find(b"attn_q.weight",width,width)?,
        k:find(b"attn_k.weight",width,kv_width)?,v:find(b"attn_v.weight",width,kv_width)?,
        attention:find(b"attn_output.weight",width,width)?,ffn_norm:find(b"ffn_norm.weight",width,1)?,
        gate:find(b"ffn_gate.weight",width,hidden)?,up:find(b"ffn_up.weight",width,hidden)?,
        down:find(b"ffn_down.weight",hidden,width)?,biases:Some([q_bias,k_bias,v_bias])})
}
