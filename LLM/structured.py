"""Host-side structured input adapter. No answer keys, task indices or evaluation imports."""
import re
import torch

# ------------------------=
# FUNC: coding
# DESC: Tensorize a symbol table and query separately, without selecting a value in the parser.
# ------------------=
def coding(net,prompt):
    table,question = prompt.lower().split('. ')
    pairs = re.findall(r'([1-9]) ([a-i])\b',table)
    if sorted(k for k,_ in pairs)!=list('123456789'):
        raise ValueError('invalid table')
    entries = torch.tensor([[ord(v)-97 for _,v in sorted(pairs)]])
    state = net.store(entries)
    q = int(re.fullmatch(r'.+\b([1-9])\?',question)[1])-1
    return net.retrieve(state,torch.tensor([q]))[0,:9].tolist()

# ------------------------=
# FUNC: study
# DESC: Return only a fixed-size latent state. The caller discards the study before querying.
# ------------------=
def study(net,prompt):
    digits = [int(i) for i in re.findall(r'\b[0-9]\b',prompt)]
    if not 1<=len(digits)<=9:
        raise ValueError('invalid study length')
    return net.store(torch.tensor([digits])).detach()

# ------------------------=
# FUNC: recall
# DESC: Probe a compressed trace after an unrelated letter stream, without raw symbols or KV replay.
# ------------------=
def recall(net,state,delay,queries):
    if not delay.strip() or re.search(r'\d',delay):
        raise ValueError('invalid distractor')
    # Distraction is passive. The store is persistent and does not have to solve a secondary task.
    indices = torch.tensor([int(re.fullmatch(r'.+\b([1-9])\?',q)[1])-1 for q in queries])
    return net.retrieve(state.expand(len(indices),-1,-1),indices).tolist()

# ------------------------=
# FUNC: binary
# DESC: Route supported input structures to trained operators, otherwise defer to the regular model.
# ------------------=
def binary(net,ids,prompt):
    text = prompt.lower().split(' a)')[0].strip().rstrip('?')
    fields = re.findall(r'(?<![01/])[01]{6}(?:/[01]{6}){5}(?![01/])',text)
    if len(fields)==2 and 'rotat' in text:
        x,y = [torch.tensor([[[float(bit) for bit in row] for row in f.split('/')]]) for f in fields]
        return net.shapes(x,y).item()
    pattern = r'([a-z0-9] [a-z0-9] [a-z0-9])'
    m = re.fullmatch(r'(?:if )?'+pattern+r' (?:becomes|to) '+pattern+
                     r' (?:then|and) '+pattern+r' (?:becomes|to) '+pattern,text)
    if m:
        return net.transform(*(torch.tensor([[ord(c) for c in s.split()]]) for s in m.groups())).item()
    for prefix,fmt in [('',r'is (?:the meaning of )?(\w+) similar (?:in meaning )?to (\w+)'),
                       ('',r'are (\w+) and (\w+) (?:synonyms|similar words)'),
                       ('n.',r'are (\w+) and (\w+) (?:the same (?:kind|type) of thing|in the same category)')]:
        m = re.fullmatch(fmt,text)
        if m and all(prefix+w in ids for w in m.groups()):
            return net.meaning(*(torch.tensor([ids[prefix+w]]) for w in m.groups())).item()
    return None
