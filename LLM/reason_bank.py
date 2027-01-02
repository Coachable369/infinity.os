"""Specialize one resident expert for relative symbol positions and learn sparse sequence routing."""
from bench.archive_paths import run_file
import copy
import os
import sys
import struct
import time
import json
import torch
from torch.nn import functional as F
from cognitive_bank import unpack, UP, OFFSET, STRIDE, WIDTH, HIDDEN, pack
from reason_train import (SEED, ROOT, SOURCE, BANK, continuation, curriculum, signature, digest, expand,
                          fingerprint, words, backbone, evaluate)

# ------------------------=
# FUNC: relative
# DESC: Encode bounded recurrence distances without parsing a rule, comparing outputs or reading a key.
# ------------------=
def relative(tokens):
    v = [0.]*128
    seen = {}
    pos = 0
    for w in tokens:
        if len(w)==1 and w.isalnum():
            d = pos-seen.get(w,-8)
            v[pos*8+(d if d<8 else 0)] = 1.
            seen[w] = pos
            pos += 1
            if pos==16:
                break
    return v

# ------------------------=
# FUNC: learn
# DESC: Fit the router on replay and new lessons, retaining the old attention path for general text.
# ------------------=
def learn(groups,old,ids):
    rows = []
    for k,g in old.items():
        if k not in ('image','mapping','reorder','ordinal'):
            rows.extend(([ids.get(t,1) for t in words(q,True)],0) for _,_,q in g[:2000])
    for k,g in groups.items():
        rows.extend(([ids[w] for w in words(q,True)],2 if k=='analogy' else 1) for q,*_ in g[256:4256])
    layer = torch.nn.EmbeddingBag(len(ids),3,mode='sum',padding_idx=0)
    torch.nn.init.zeros_(layer.weight)
    opt = torch.optim.AdamW(layer.parameters(),lr=.035)
    x = torch.nn.utils.rnn.pad_sequence([torch.tensor([2]+t) for t,_ in rows],batch_first=True)
    y = torch.tensor([k for _,k in rows])
    for _ in range(12):
        for ix in torch.randperm(len(x)).split(256):
            loss = F.cross_entropy(layer(x[ix]),y[ix])
            opt.zero_grad()
            loss.backward()
            torch.nn.utils.clip_grad_norm_(layer.parameters(),1.,error_if_nonfinite=True)
            opt.step()
    return layer.weight.detach(),opt.state_dict(),len(rows),sum(len(t)+1 for t,_ in rows)*12

# ------------------------=
# FUNC: specialize
# DESC: Resume an existing low-traffic expert, supervise its full vocabulary projection, then round-trip Q4.
# ------------------=
def specialize(raw,g,head,ids):
    x = torch.tensor([relative(words(q,True)) for q,*_ in g])
    y = torch.tensor([ids[t] for _,t,*_ in g])
    up = unpack(raw,HIDDEN,WIDTH).requires_grad_()
    down = unpack(raw[UP:],WIDTH,HIDDEN).requires_grad_()
    opt = torch.optim.AdamW([up,down],lr=.001)
    stats = []
    best = float("inf")
    norms = []
    for epoch in range(7):
        for ix in (torch.randperm(len(x)-256)+256).split(128):
            logits = head(F.linear(F.relu(F.linear(x[ix],up)),down))
            loss = F.cross_entropy(logits,y[ix])
            opt.zero_grad()
            loss.backward()
            norms.append(float(torch.nn.utils.clip_grad_norm_([up,down],3.,error_if_nonfinite=True)))
            opt.step()
        with torch.no_grad():
            a,u = pack(up)
            b,d = pack(down)
            scores = head(F.linear(F.relu(F.linear(x[:256],u)),d))
            stats.append(dict(epoch=epoch+1,nll=float(F.cross_entropy(scores,y[:256])),
                              correct=int((scores.argmax(1)==y[:256]).sum()),n=256))
            if stats[-1]["nll"] < best:
                best = stats[-1]["nll"]
                selected = epoch+1
                weights = a+b
                saved = copy.deepcopy(dict(up=up.detach(),down=down.detach(),optimizer=opt.state_dict(),rng=torch.get_rng_state()))
            elif epoch+1-selected>=2:
                break
    return weights,saved,dict(selected=selected,
        curve=stats,steps=len(norms),max_norm=max(norms),clipped=sum(n>3 for n in norms),
        tokens=len(stats)*sum(len(words(q,True))+1 for q,*_ in g[256:]),examples=len(stats)*(len(g)-256))

# ------------------------=
# FUNC: assemble
# DESC: Bind both sequence encoders, route weights and actual expert bank in one digest chain.
# ------------------=
def assemble(src):
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    meta = json.loads((src/'training.json').read_bytes())
    from versions import current,paths
    active=current()
    bank_dir,model_dir=paths(active)
    parent = json.loads((bank_dir/'core.json').read_bytes())
    if not active.get('legacy') and (meta.get('parent_bank')!=active['bank'] or meta['parent']!=active['encoder']):
        raise ValueError('stale continuation')
    replay = json.loads(BANK.read_bytes())
    prior = ROOT/'runs'/parent['build']/'core.bin'
    groups = curriculum()
    _,old,_,previous,_,cal = continuation()
    if (digest(prior)!=parent['sha256'] or digest(run_file(model_dir))!=parent['backbone_sha256']
        or signature(groups)!=meta['data'] or digest(src/'state.pt')!=meta['optimizer_sha256']
        or expand(old,previous,cal)!=replay['extra'] or fingerprint(previous)!=replay['train_sha256']):
        raise ValueError('parent mismatch')
    vocab = torch.load(src/'state.pt',weights_only=True,map_location='cpu')['vocab']
    ids = {w:i for i,w in enumerate(vocab)}
    net = backbone(vocab,run_file(src))
    dev = {k:[([2]+[ids[w] for w in words(q,True)]+[3],ids[y],a,b) for q,y,a,b in g[:256]] for k,g in groups.items()}
    validation = evaluate(net,dev)
    bank = bytearray(prior.read_bytes())
    if active.get('legacy'):
        router,opt,examples,tokens = learn(groups,previous,ids)
        route = min(range(len(parent['route_tokens'])),key=parent['route_tokens'].__getitem__)
    else:
        if digest(bank_dir/'state.pt')!=active['optimizer']:
            raise ValueError('changed bank optimizer')
        prior_state=torch.load(bank_dir/'state.pt',map_location='cpu',weights_only=True)
        router,opt,examples,tokens=prior_state['router'],prior_state['optimizer'],0,0
        route=parent['route']
    pos = OFFSET+route*STRIDE
    if active.get('legacy'):
        expert,state,details = specialize(bank[pos:pos+STRIDE],groups['analogy'],net.output,ids)
        bank[pos:pos+STRIDE] = expert
    else:
        state,details=prior_state['specialist'],dict(frozen=True,steps=0,tokens=0)
    base,new = (run_file(SOURCE)).read_bytes(),(run_file(src)).read_bytes()
    visual={}
    if len(sys.argv)==3:
        raw=(run_file(model_dir)).read_bytes()
        if raw.startswith(b'ORBR03\0\0'):
            n=struct.unpack_from('<I',raw,8)[0]
            raw=raw[16:16+n]
        view=ROOT/'runs'/sys.argv[2]
        visual=json.loads((view/'training.json').read_bytes())
        if (not raw.startswith(b'ORBR02\0\0') or visual['device']!='cpu' or visual['build']!=view.name
            or digest(view/'vision.bin')!=visual['sha256'] or digest(view/'state.pt')!=visual['optimizer_sha256']
            or digest(run_file(src))!=meta['sha256']):
            raise ValueError('invalid spatial continuation')
        bundle=struct.pack('<8sII',b'ORBR03\0\0',len(raw),len(new))+raw+new+(view/'vision.bin').read_bytes()
    else:
        if not active.get('legacy'):
            raw=(run_file(model_dir)).read_bytes()
            if not raw.startswith(b'ORBR02\0\0'):
                raise ValueError('spatial checkpoint required')
            base=raw[20:20+struct.unpack_from('<I',raw,8)[0]]
        bundle = struct.pack('<8sIII',b'ORBR02\0\0',len(base),len(new),route)+base+new+router.numpy().astype('<f4').tobytes()
    (out/'ariaes.bin').write_bytes(bundle)
    sha = digest(out/'ariaes.bin')
    bank[20:52] = bytes.fromhex(sha)
    (out/'core.bin').write_bytes(bank)
    torch.save(dict(specialist=state,router=router,optimizer=opt,rng=torch.get_rng_state()),out/'state.pt')
    log = dict(build=out.name,parent_sha256=parent['sha256'],backbone_sha256=sha,sha256=digest(out/'core.bin'),
               device='cpu',updated=int(bool(active.get('legacy'))),route=route,extra=replay['extra'],train_sha256=replay['train_sha256'],
               continuation=meta['data'],encoder=src.name,encoder_sha256=meta['sha256'],quantized=validation,
               router_examples=examples,router_tokens=tokens,expert=details,optimizer_sha256=digest(out/'state.pt'),
               seconds=round(time.monotonic()-start,3))
    if visual:
        log['spatial']=visual
    (out/'core.json').write_text(json.dumps(log,indent=2,allow_nan=False)+'\n')
    print(log,flush=True)

if __name__=='__main__':
    assemble(ROOT/'runs'/sys.argv[1])
