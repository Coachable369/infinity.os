"""CPU-only continuation of the promoted Q4 bank. The trainer has no assessment dependency."""
from bench.archive_paths import run_file
import json
import os
import struct
import sys
import time

import torch
import torch.nn.functional as F
from cognitive_bank import OFFSET, STRIDE, UP, HIDDEN, WIDTH, unpack, pack, digest
from meaning_train import graph
from versions import ROOT, current, paths, read

SEED=857612

# ------------------------=
# FUNC: examples
# DESC: Teach elementary state transitions, never complete chains or natural-language templates.
# ------------------=
def examples(kind):
    # State 0 is unknown, 1 agrees, 2 disagrees. Link 0 is absent, 1 forward, 2 inverse.
    # For directed rules link 2 denotes an incoming arrow and carries no forward evidence.
    x=torch.zeros(9,WIDTH)
    y=[]
    for i in range(9):
        state,link=divmod(i,3)
        x[i,state]=x[i,3+link]=x[i,6]=1.
        if not state or not link or (kind==1 and link==2):
            y.append(0)
        else:
            y.append(state if link==1 else 3-state)
    return x,torch.tensor(y)

# ------------------------=
# FUNC: lexical
# DESC: Learn semantic relatedness and equivalence from existing edges, random contrasts and opposing words.
# ------------------=
def lexical(state,kind):
    _,_,links,near,held,opp=graph()
    ids={w:i for i,w in enumerate(state['vocab'])}
    blocked={tuple(sorted((ids[a],ids[b]))) for a,b in held}
    same={tuple(sorted((ids[a],ids[b]))) for a in links for b in links[a] if a!=b}
    related={tuple(sorted((ids[a],ids[b]))) for a in near for b in near[a] if a!=b}
    opposite={tuple(sorted((ids[a],ids[b]))) for a,b in opp if a in ids and b in ids and a!=b}
    good=((same|related|opposite) if kind==2 else (same-opposite))-blocked
    pos=torch.tensor(sorted(good))
    pos=pos[torch.randperm(len(pos))[:16000]]
    x,y=pos.T
    neg=set()
    forbidden=blocked|good|related|opposite
    for i,j in zip(x.tolist(),y.roll(1).tolist()):
        key=tuple(sorted((i,j)))
        if i!=j and key not in forbidden:
            neg.add(key)
    if kind==3:
        neg.update(opposite-blocked)
    neg=torch.tensor(sorted(neg))
    neg=neg[torch.randperm(len(neg))[:len(pos)]]
    pairs=torch.cat([pos,neg])
    pairs,indices=torch.sort(pairs,1)
    labels=torch.arange(len(pairs))<len(pos)
    order=torch.randperm(len(pairs))
    pairs,labels=pairs[order],labels[order]
    a,b=pairs.T
    x=torch.zeros(len(a),WIDTH)
    x[:,0]=1.
    for offset,table in [(1,state['table']),(2,state['vectors'])]:
        q=(table*127).round()/127
        x[:,offset]=(q[a]*q[b]).sum(1)
        x[:,offset+2]=(q[a]-q[b]).abs().sum(1)/16
        x[:,offset+4]=(q[a].norm(dim=1)*q[b].norm(dim=1))
    # Fold 200 dimensions into 100 symmetric interactions without an extra embedding table.
    x[:,8:108]=(q[a]*q[b]).reshape(len(a),100,2).sum(2)*4
    return x,labels.long(),pairs

# ------------------------=
# FUNC: q8
# DESC: Simulate the activation scaling used at both projections by the native CPU kernel.
# ------------------=
def q8(x):
    peak=x.abs().amax(1,keepdim=True).clamp_min(1e-12)
    return ((x/peak*127).round()/127)*peak

# ------------------------=
# FUNC: fit
# DESC: Tune both matrices of a pre-existing route then select by held-out post-quantization loss.
# ------------------=
def fit(raw,kind,data):
    x,y=data[:2]
    x=q8(x)
    up=unpack(raw,HIDDEN,WIDTH).requires_grad_()
    down=unpack(raw[UP:],WIDTH,HIDDEN).requires_grad_()
    # Leave the remaining output coordinates intact for the general residual path.
    count=3 if kind<2 else 2
    output=down[:count].detach().clone().requires_grad_()
    opt=torch.optim.AdamW([up,output],lr=.003 if kind<2 else .001,weight_decay=.001)
    n=0 if kind<2 else 1536
    valid=slice(0,n or len(y))
    best=float('inf')
    log=dict(curve=[],kind=kind,train=len(y)-n,valid=n,clipped=0)
    steps=80 if kind<2 else 360
    for step in range(steps+1):
        if step%20==0:
            with torch.no_grad():
                a,u=pack(up)
                b,d=pack(torch.cat([output,down[count:]]))
                logits=q8(F.relu(x[valid]@u.T))@d[:count].T
                loss=F.cross_entropy(logits,y[valid]).item()
                correct=int((logits.argmax(1)==y[valid]).sum())
                log['curve'].append([step,loss,correct])
                if loss<best:
                    best=loss
                    log['selected']=step
                    result=a+b
                    import copy
                    state=copy.deepcopy(dict(up=up.detach(),output=output.detach(),optimizer=opt.state_dict(),rng=torch.get_rng_state()))
        if step==steps:
            break
        idx=torch.randint(n,len(y),(128,)) if n else torch.arange(len(y))
        z=F.relu(x[idx]@up.T)
        logits=z@output.T
        loss=F.cross_entropy(logits,y[idx])
        opt.zero_grad(set_to_none=True)
        loss.backward()
        norm=torch.nn.utils.clip_grad_norm_([up,output],3.,error_if_nonfinite=True)
        log['clipped']+=int(norm>3.)
        opt.step()
    if not log['selected'] or (not n and log['curve'][log['selected']//20][2]!=9):
        raise ArithmeticError('expert failed to learn')
    if n:
        state['pairs']=data[2]
        state['labels']=y
    return result,state,log

# ------------------------=
# FUNC: train
# DESC: Bind the updated expert matrices to an otherwise unchanged 0.6 model and save resumable state.
# ------------------=
def train(replay):
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    start=time.monotonic()
    active=current()
    base,model=paths(active)
    meta=read(base/'core.json')
    history=read(replay/'replay.json')
    src=ROOT/'runs'/meta['language']['build']/'meaning.pt'
    if history['parent']!=active['bank'] or history['sha256']!=digest(replay/'core.bin'):
        raise ValueError('invalid replay')
    for f,h in [(src,meta['language']['optimizer_sha256']),(run_file(model),active['model']),
                (base/'state.pt',active['optimizer']),(base/'core.bin',active['bank'])]:
        if digest(f)!=h:
            raise ValueError('invalid parent')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    language=torch.load(src,weights_only=True,map_location='cpu')
    state=torch.load(base/'state.pt',weights_only=True,map_location='cpu')
    state['reasoning']={}
    raw=bytearray((replay/'core.bin').read_bytes())
    bundle=(run_file(model)).read_bytes()
    if bundle[:8]!=b'ORBR04\0\0':
        raise ValueError('unexpected parent')
    routes=history['reserved']
    # Exactly four u32 route indices before the unmodified nested ORBR04 payload.
    (out/'ariaes.bin').write_bytes(struct.pack('<8s4I',b'ORBR05\0\0',*routes)+bundle)
    backbone=digest(out/'ariaes.bin')
    raw[20:52]=bytes.fromhex(backbone)
    logs=[]
    for kind,j in enumerate(routes):
        pos=OFFSET+j*STRIDE
        data=examples(kind) if kind<2 else lexical(language,kind)
        packed,save,log=fit(raw[pos:pos+STRIDE],kind,data)
        raw[pos:pos+STRIDE]=packed
        state['reasoning'][j]=save
        logs.append(log)
        print(j,log['curve'][0],log['curve'][log['selected']//20],flush=True)
    torch.save(state,out/'state.pt')
    (out/'core.bin').write_bytes(raw)
    meta.update(build=out.name,device='cpu',parent_sha256=active['bank'],backbone_sha256=backbone,
                sha256=digest(out/'core.bin'),optimizer_sha256=digest(out/'state.pt'),updated=len(history['updated'])+4,
                replay=history,expert=dict(seed=SEED,optimizer='AdamW',routes=routes,training=logs),
                seconds=time.monotonic()-start)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')
    print(out,meta['updated'],meta['seconds'],flush=True)

if __name__=='__main__':
    train(ROOT/'runs'/sys.argv[1])
