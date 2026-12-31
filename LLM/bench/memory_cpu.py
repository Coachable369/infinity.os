"""Delay-only KV relay for Hermes. A probe cannot attend to a study token at any depth."""
import torch
import torch.nn.functional as F
from hermes_matrix import MODEL, gguf, native, unpack, rotate
from standard_hermes import pick

# ------------------------=
# FUNC: parts
# DESC: Compute exact token boundaries from ChatML, independent of positional answer labels.
# ------------------=
def parts(trials):
    texts = []
    for study,delay,qs in trials:
        texts.extend([study,study+'\t'+delay])
        texts.extend(study+'\t'+delay+'\t'+q for q in qs)
    rows = iter(native(texts,'digits'))
    result = []
    for _,_,qs in trials:
        first,second = next(rows),next(rows)
        answers = first[:10]
        a,b = len(first)-10,len(second)-10
        probes = [next(rows) for _ in qs]
        if not all(r[:len(first)]==first and r[:len(second)]==second for r in probes):
            raise ValueError('inconsistent chat delimiters')
        result.append((a,b,[r[10:] for r in probes]))
    return answers,result

# ------------------------=
# FUNC: relay
# DESC: Mask the full study block including its header for every query and forbid all future keys.
# ------------------=
def relay(length,a,b):
    if not 0<a<b<length:
        raise ValueError('invalid delay boundaries')
    mask = torch.ones(length,length,dtype=torch.bool).tril()
    mask[b:,:a] = False
    return mask

# ------------------------=
# FUNC: recall
# DESC: Cache only delay states for query attention, scoring ten digit labels without answer replay.
# ------------------=
@torch.inference_mode()
def recall(trials):
    torch.set_num_threads(4)
    labels,records = parts(trials)
    tensors = {t.name:t for t in gguf.GGUFReader(MODEL).tensors}
    tokens = sorted(set(labels).union(*(set(row) for _,_,rows in records for row in rows)))
    lookup = {v:i for i,v in enumerate(tokens)}
    table = unpack(tensors['token_embd.weight'],tokens)
    freq = 500000.**(-torch.arange(64)/64.) / unpack(tensors['rope_freqs.weight'])
    batches = []
    for a,b,rows in records:
        n = len(rows[0])
        if not all(len(r)==n for r in rows):
            raise ValueError('nonuniform queries')
        batch = table[torch.tensor([[lookup[v] for v in r] for r in rows])]
        angles = torch.arange(n)[:,None,None]*freq
        batches.append((batch,torch.polar(torch.ones_like(angles),angles),relay(n,a,b)))
    del records,tokens,rows,trials
    for i in range(28):
        w = {name:unpack(tensors[f'blk.{i}.{name}.weight']) for name in
             ('attn_norm','attn_q','attn_k','attn_v','attn_output','ffn_norm','ffn_gate','ffn_up','ffn_down')}
        for x,phase,mask in batches:
            y = F.rms_norm(x,(3072,),w['attn_norm'],1e-5)
            q = rotate(F.linear(y,w['attn_q']),phase)
            k = rotate(F.linear(y,w['attn_k']),phase)
            v = F.linear(y,w['attn_v']).unflatten(-1,(8,128)).transpose(1,2)
            a = F.scaled_dot_product_attention(q,k.repeat_interleave(3,1),v.repeat_interleave(3,1),attn_mask=mask)
            x.add_(F.linear(a.transpose(1,2).reshape_as(x),w['attn_output']))
            y = F.rms_norm(x,(3072,),w['ffn_norm'],1e-5)
            x.add_(F.linear(F.silu(F.linear(y,w['ffn_gate']))*F.linear(y,w['ffn_up']),w['ffn_down']))
        del w
        if (i+1)%4==0:
            print('delay',i+1,flush=True)
    norm = unpack(tensors['output_norm.weight'])
    head = table[[lookup[v] for v in labels]]
    return [[pick(row) for row in F.linear(F.rms_norm(x[:,-1],(3072,),norm,1e-5),head).tolist()]
            for x,_,_ in batches]
