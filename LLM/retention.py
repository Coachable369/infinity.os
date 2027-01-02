"""Resume the promoted transformer on delayed retrieval, keeping the original text expert frozen."""
from bench.archive_paths import run_file
import json
import os
import random
import time
import torch
from torch.nn import functional as F
from reason_train import ROOT, Ariaes, curriculum, signature, digest, states, evaluate, words, export
from versions import current,paths

# ------------------------=
# FUNC: sequences
# DESC: Generate independent recall spans, varied distractors and random probes without reading test data.
# ------------------=
def sequences(ids,rng,n):
    rows=[]
    for _ in range(n):
        length=rng.randint(3,9)
        seq=rng.choices('0123456789',k=length)
        seq[rng.randrange(1,length)]=seq[0]
        j=rng.randrange(length)
        start=rng.choice(['learn digits','store numbers','learn numbers','remember numbers'])
        delay=rng.choice(['wait','next','pause'])+' '+' '.join(rng.choices('abcdefghijklmnopqrstuvwxyz',k=rng.choice([4,5,5,5,6,7])))
        end=rng.choice(['then what number at','now which digit at','now which number at','then which digit at'])
        q=f'{start} {" ".join(seq)} {delay} {end} {j+1}'
        rows.append(([2]+[ids[t] for t in words(q,True)]+[3],ids[seq[j]],length+3,length+3+len(delay.split())))
    return rows

# ------------------------=
# FUNC: train
# DESC: Restore full optimizer and RNG, continue causal masked attention and retain best development loss.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    t=time.monotonic()
    release=current()
    bank,model=paths(release)
    src=ROOT/'runs'/release['encoder']
    meta=json.loads((src/'training.json').read_bytes())
    for path,expected in [(src/'state.pt',release['encoder_optimizer']),(src/'inputs.json',meta['inputs_sha256']),
                          (bank/'core.bin',release['bank']),(run_file(model),release['model'])]:
        if digest(path)!=expected:
            raise ValueError('invalid promoted training input')
    state=torch.load(src/'state.pt',map_location='cpu',weights_only=True)
    vocab=state['vocab']
    ids={w:i for i,w in enumerate(vocab)}
    net=Ariaes(len(vocab)).cpu()
    net.load_state_dict(state['model'])
    net.pixels.requires_grad_(False)
    opt=torch.optim.AdamW(net.parameters())
    opt.load_state_dict(state['optimizer'])
    if any(int(s['step'])!=state['step'] for s in opt.state.values()):
        raise ValueError('unpaired optimizer')
    rng=random.Random()
    rng.setstate(state['rng'])
    torch.set_rng_state(state['torch_rng'])
    groups=curriculum()
    if signature(groups)!=meta['data']:
        raise ValueError('corpus drift')
    old=[([2]+[ids[t] for t in words(q,True)]+[3],ids[y],a,b) for q,y,a,b in groups['memory']]
    extra=sequences(ids,random.Random(953021),32000)
    dev={'memory':old[:256],'varied':extra[:512]}
    held={tuple(x) for g in dev.values() for x,*_ in g}
    pool=[row for row in old[256:]+extra[512:] if tuple(row[0]) not in held]
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    report=dict(device='cpu',threads=4,build=folder.name,parent=src.name,parent_bank=release['bank'],data=meta['data'],
                resumed=state['step'],moments=len(opt.state),initial=evaluate(net,dev),curve=[],optimizer='AdamW',
                dataset=len({tuple(x) for x,*_ in pool}),prior_inputs=meta['inputs_sha256'])
    print(folder,report,flush=True)
    seen=set()
    tokens=0
    norms=[]
    losses=[]
    best=float('inf')
    steps=1800
    for i in range(steps):
        batch=rng.sample(pool,48)
        seen.update(tuple(x) for x,*_ in batch)
        tokens+=sum(len(x)+1 for x,*_ in batch)
        for group in opt.param_groups:
            group['lr']=.00038*(1-.9*i/steps)
        h,y=states(net,batch)
        loss=F.cross_entropy(net.output(h),y)
        opt.zero_grad(set_to_none=True)
        loss.backward()
        norms.append(float(torch.nn.utils.clip_grad_norm_(net.parameters(),3.,error_if_nonfinite=True)))
        opt.step()
        losses.append(float(loss.detach()))
        if (i+1)%300==0:
            scores=evaluate(net,dev)
            point=dict(step=state['step']+i+1,dev=scores,loss=sum(losses[-300:])/300)
            report['curve'].append(point)
            print(point,flush=True)
            cost=sum(v['nll'] for v in scores.values())
            if cost<best:
                best=cost
                report['selected']=point['step']
                torch.save(dict(model=net.state_dict(),optimizer=opt.state_dict(),rng=rng.getstate(),
                                torch_rng=torch.get_rng_state(),step=point['step'],vocab=vocab),folder/'state.pt')
                (folder/'ariaes.bin').write_bytes(export(net,vocab))
    seen.update(held)
    history=set(map(tuple,json.loads((src/'inputs.json').read_bytes())))
    (folder/'inputs.json').write_text(json.dumps(sorted(history|seen),separators=(',',':')))
    report.update(steps=steps,examples=steps*48,tokens=tokens,unique=len(seen-held),max_norm=max(norms),
                  median_norm=sorted(norms)[steps//2],clipped=sum(v>3 for v in norms),seconds=round(time.monotonic()-t,3),
                  sha256=digest(folder/'ariaes.bin'),optimizer_sha256=digest(folder/'state.pt'),inputs_sha256=digest(folder/'inputs.json'))
    (folder/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
