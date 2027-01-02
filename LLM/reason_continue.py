"""Continue optimizer moments and supervise correspondence attention on training permutations only."""
import os
import random
import time
import json
import torch
from torch.nn import functional as F
from reason_train import ROOT, SEED, Ariaes, digest, curriculum, signature, evaluate, states, export, words, WIDTH

# ------------------------=
# FUNC: bind
# DESC: Direct an attention head to prior occurrences, then compare learned hidden states across sequences.
# ------------------=
def bind(net,batch,symbols):
    data,y,_,_ = zip(*batch)
    n = len(data)
    size = max(map(len,data))
    x = torch.tensor([s+[0]*(size-len(s)) for s in data])
    mask = symbols[x]
    # Preserve the original 13-position exclusion for this auxiliary attention loss only.
    mask[torch.arange(size)>=torch.tensor(list(map(len,data)))[:,None]-13] = False
    pairs = mask[:,:,None] & mask[:,None,:] & (x[:,:,None]==x[:,None,:])
    hits = pairs.tril(-1)
    relevant = hits.any(-1)
    h = net.token(x)+net.position.weight[:size]
    block = net.layers[0]
    q,k,_ = block.qkv(F.rms_norm(h,(WIDTH,),eps=1e-5)).reshape(n,size,3,4,32).unbind(2)
    att = ((q[:,:,0]@k[:,:,0].transpose(1,2))/32**.5).masked_fill(~torch.ones(size,size,dtype=torch.bool).tril(),-1e4)
    loss = F.cross_entropy(att[relevant],hits.float().argmax(-1)[relevant])
    h = net.layers(h)[torch.arange(n),torch.tensor(list(map(len,data)))-1]
    logits = net.output(F.rms_norm(h,(WIDTH,),eps=1e-5))
    return F.cross_entropy(logits,torch.tensor(y))+.15*loss

# ------------------------=
# FUNC: resume
# DESC: Preserve the optimizer and RNG state, oversample hard tasks and monitor development generalization.
# ------------------=
def resume(parent):
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    meta = json.loads((parent/'training.json').read_bytes())
    groups = curriculum()
    if signature(groups)!=meta['data'] or digest(parent/'state.pt')!=meta['optimizer_sha256']:
        raise ValueError('resume state mismatch')
    check = torch.load(parent/'state.pt',map_location='cpu',weights_only=True)
    vocab = check['vocab']
    ids = {w:i for i,w in enumerate(vocab)}
    model = Ariaes(len(vocab)).cpu()
    model.load_state_dict(check['model'])
    model.pixels.requires_grad_(False)
    optimizer = torch.optim.AdamW(model.parameters())
    optimizer.load_state_dict(check['optimizer'])
    if any(int(s['step'])!=check['step'] for s in optimizer.state.values()):
        raise ValueError('optimizer step mismatch')
    rng = random.Random()
    rng.setstate(check['rng'])
    torch.set_rng_state(check['torch_rng'])
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    rows = {k:[([2]+[ids[w] for w in words(q,True)]+[3],ids[y],a,b) for q,y,a,b in group] for k,group in groups.items()}
    symbol = torch.tensor([len(w)==1 and w.isalnum() for w in vocab])
    dev = {k:v[:256] for k,v in rows.items()}
    train = {k:v[256:] for k,v in rows.items()}
    steps = 1800
    schedule = ['analogy','memory','analogy','concept','analogy','memory','mapping','analogy','memory','meaning']
    report = dict(build=folder.name,device='cpu',threads=4,parent=parent.name,data=meta['data'],
                  resumed=check['step'],moments=len(optimizer.state),curve=[])
    seen,norms,losses = set(),[],[]
    tokens = 0
    print(folder,report,flush=True)
    for i in range(steps):
        task = schedule[i%len(schedule)]
        sample = rng.sample(train[task],48)
        tokens += sum(len(x)+1 for x,_,_,_ in sample)
        seen.update(tuple(x) for x,_,_,_ in sample)
        for group in optimizer.param_groups:
            group['lr'] = .00085*(1-.85*i/steps)
        if task=='analogy':
            loss = bind(model,sample,symbol)
        else:
            h,y = states(model,sample)
            loss = F.cross_entropy(model.output(h),y)
        optimizer.zero_grad(set_to_none=True)
        loss.backward()
        norm = float(torch.nn.utils.clip_grad_norm_(model.parameters(),3.,error_if_nonfinite=True))
        optimizer.step()
        norms.append(norm)
        losses.append(float(loss.detach()))
        if (i+1)%300==0:
            r = dict(step=check['step']+i+1,dev=evaluate(model,dev),loss=sum(losses[-300:])/300)
            report['curve'].append(r)
            print(r,round(time.monotonic()-start,2),flush=True)
    torch.save(dict(model=model.state_dict(),optimizer=optimizer.state_dict(),rng=rng.getstate(),
                    torch_rng=torch.get_rng_state(),step=steps+check['step'],vocab=vocab),folder/'state.pt')
    path = folder/'ariaes.bin'
    path.write_bytes(export(model,vocab))
    report.update(steps=steps,examples=48*steps,unique=len(seen),tokens=tokens,clipped=sum(v>3. for v in norms),
                  max_norm=max(norms),median_norm=sorted(norms)[steps//2],seconds=round(time.monotonic()-start,3),
                  sha256=digest(path),optimizer_sha256=digest(folder/'state.pt'))
    (folder/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    import sys
    resume(ROOT/'runs'/sys.argv[1])
