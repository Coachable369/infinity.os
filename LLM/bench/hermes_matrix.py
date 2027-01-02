"""CPU-only Hermes 3B prefill. Each attention matrix belongs to a single question."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import torch
import torch.nn.functional as F

sys.path.insert(0, os.environ.get('GGUF_PY', 'builds/.studio-work/bonsai-fast/reference/upstream/gguf-py'))
import gguf

MODEL = 'model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf'
NATIVE = 'build/cargo/release/ariaes-compare'


# ------------------------=
# FUNC: native
# DESC: Read token IDs or independent isolated predictions from the pinned native Hermes runner.
# ------------------=
def native(lines, mode):
    data = subprocess.check_output([NATIVE, mode], input=('\n'.join(lines)+'\n').encode())
    return [json.loads(row) for row in data.splitlines()]


# ------------------------=
# FUNC: unpack
# DESC: Expand one original GGUF matrix in RAM, limiting temporary dequantization buffers.
# ------------------=
def unpack(t, ids=None):
    if t.tensor_type == gguf.GGMLQuantizationType.F32:
        return torch.from_numpy(t.data.copy())
    data = t.data if ids is None else t.data[ids]
    out = torch.empty(len(data), int(t.shape[0]))
    for i in range(0, len(data), 512):
        out[i:i+512] = torch.from_numpy(gguf.dequantize(data[i:i+512],t.tensor_type))
    return out


# ------------------------=
# FUNC: rotate
# DESC: Apply the adjacent-pair Llama rotation independently at each sequence position.
# ------------------=
def rotate(x, phase):
    pairs = x.reshape(*x.shape[:-1],-1,128)
    z = torch.view_as_complex(pairs.reshape(*pairs.shape[:-1],64,2))
    return torch.view_as_real(z*phase).flatten(-2).transpose(1,2)


# ------------------------=
# FUNC: forward
# DESC: Stream one layer at a time across independent, length-bucketed examples without GPU or KV reuse.
# ------------------=
@torch.inference_mode()
def forward(lines, *, turns=False):
    torch.set_num_threads(4)
    started = time.monotonic()
    width = 5 if turns else 4
    ids = native(lines,'turns' if turns else 'tokenize')
    assert len(ids)==len(lines) and all(row[:width]==ids[0][:width] for row in ids)
    tensors = {t.name:t for t in gguf.GGUFReader(MODEL).tensors}
    emb = tensors['token_embd.weight']
    tokens = sorted({x for row in ids for x in row})
    lookup = {v:i for i,v in enumerate(tokens)}
    table = unpack(emb,tokens)
    order = sorted(range(len(ids)), key=lambda i:len(ids[i]))
    groups = []
    freq = 500000.**(-torch.arange(64)/64.) / unpack(tensors['rope_freqs.weight'])
    for i in range(0,len(order),32):
        idx = order[i:i+32]
        sizes = [len(ids[j])-width for j in idx]
        n = max(sizes)
        words = [[lookup[v] for v in ids[j][width:]]+[0]*(n-size) for j,size in zip(idx,sizes)]
        angles = torch.arange(n)[:,None,None]*freq
        groups.append((idx,torch.tensor(sizes)-1,torch.polar(torch.ones_like(angles),angles),table[torch.tensor(words)]))
    print('prefill',len(ids),sum(len(row)-width for row in ids),flush=True)
    for layer in range(28):
        w = {name:unpack(tensors[f'blk.{layer}.{name}.weight']) for name in
             ('attn_norm','attn_q','attn_k','attn_v','attn_output','ffn_norm','ffn_gate','ffn_up','ffn_down')}
        for idx,last,phase,x in groups:
            y = F.rms_norm(x,(3072,),w['attn_norm'],1e-5)
            q = rotate(F.linear(y,w['attn_q']),phase)
            k = rotate(F.linear(y,w['attn_k']),phase)
            v = F.linear(y,w['attn_v']).unflatten(-1,(8,128)).transpose(1,2)
            a = F.scaled_dot_product_attention(q,k.repeat_interleave(3,1),v.repeat_interleave(3,1),is_causal=True)
            x.add_(F.linear(a.transpose(1,2).reshape_as(x),w['attn_output']))
            y = F.rms_norm(x,(3072,),w['ffn_norm'],1e-5)
            x.add_(F.linear(F.silu(F.linear(y,w['ffn_gate']))*F.linear(y,w['ffn_up']),w['ffn_down']))
        del w
        print('layer',layer+1,round(time.monotonic()-started,2),flush=True)
    scores = torch.empty(len(ids),width)
    for idx,last,phase,x in groups:
        y = F.rms_norm(x[torch.arange(len(idx)),last],(3072,),unpack(tensors['output_norm.weight']),1e-5)
        scores[idx] = F.linear(y,table[[lookup[v] for v in ids[0][:width]]])
    assert scores.isfinite().all()
    return scores.tolist()


if __name__ == '__main__':
    lines = Path(sys.argv[1]).read_text().splitlines()
    Path(sys.argv[2]).write_text(json.dumps(forward(lines))+'\n')
