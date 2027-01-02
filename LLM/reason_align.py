"""Learn resilience to unfamiliar phrasing by corrupting context words on training inputs only."""
import json
import os
import random
import sys
import time
import torch
from torch.nn import functional as F
from reason_train import ROOT, Ariaes, curriculum, signature, digest, states, evaluate, words, export, BINARY

# ------------------------=
# FUNC: align
# DESC: Resume AdamW on conditionally masked lexical context while replaying the other tasks.
# ------------------=
def align(parent,release=None):
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    meta = json.loads((parent/'training.json').read_bytes())
    groups = curriculum()
    if digest(parent/'state.pt')!=meta['optimizer_sha256'] or signature(groups)!=meta['data']:
        raise ValueError('continuation mismatch')
    state = torch.load(parent/'state.pt',map_location='cpu',weights_only=True)
    if release and (release['encoder_optimizer']!=meta['optimizer_sha256'] or release['encoder']!=parent.name):
        raise ValueError('wrong optimizer for promoted release')
    if any(int(s['step'])!=state['step'] for s in state['optimizer']['state'].values()):
        raise ValueError('inconsistent optimizer step')
    vocab = state['vocab']
    ids = {w:i for i,w in enumerate(vocab)}
    net = Ariaes(len(vocab)).cpu()
    net.load_state_dict(state['model'])
    net.pixels.requires_grad_(False)
    opt = torch.optim.AdamW(net.parameters())
    opt.load_state_dict(state['optimizer'])
    torch.set_rng_state(state['torch_rng'])
    rng = random.Random()
    rng.setstate(state['rng'])
    rows = {k:[([2]+[ids[w] for w in words(q,True)]+[3],ids[y],a,b) for q,y,a,b in g] for k,g in groups.items()}
    dev = {k:g[:256] for k,g in rows.items()}
    context = {ids[w] for w in 'the in meaning meanings similar of close is are and to do have same group kind common like thing one'.split() if w in ids}
    tail = len(words(BINARY,True))+1
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    steps = 600
    report = dict(device='cpu',threads=4,build=out.name,parent=parent.name,data=meta['data'],steps=steps,
                  resumed=state['step'],moments=len(opt.state),examples=steps*48,curve=[])
    if release:
        report['parent_bank']=release['bank']
        if digest(parent/'inputs.json')!=meta['inputs_sha256']:
            raise ValueError('missing parent input history')
        report['prior_inputs']=meta['inputs_sha256']
    norms,losses = [],[]
    tokens=changed=0
    unique=set()
    for i in range(steps):
        task = ('meaning','concept','memory','meaning','mapping','concept')[i%6]
        batch = []
        for x,y,a,b in rng.sample(rows[task][256:],48):
            if task in ('meaning','concept') and rng.random()<.7:
                x = x.copy()
                for j in range(1,len(x)-tail):
                    if x[j] in context and rng.random()<.28:
                        x[j] = rng.choice([1,rng.randrange(6,len(vocab))])
                        changed+=1
            batch.append((x,y,a,b))
            unique.add(tuple(x))
            tokens += len(x)+1
        for g in opt.param_groups:
            g['lr']=.00025*(1-.85*i/steps)
        h,y = states(net,batch)
        loss = F.cross_entropy(net.output(h),y)
        opt.zero_grad(set_to_none=True)
        loss.backward()
        norms.append(float(torch.nn.utils.clip_grad_norm_(net.parameters(),3.,error_if_nonfinite=True)))
        opt.step()
        losses.append(float(loss.detach()))
        if (i+1)%200==0:
            report['curve'].append(dict(step=state['step']+i+1,loss=sum(losses[-200:])/200,dev=evaluate(net,dev)))
    torch.save(dict(model=net.state_dict(),optimizer=opt.state_dict(),rng=rng.getstate(),torch_rng=torch.get_rng_state(),
                    step=steps+state['step'],vocab=vocab),out/'state.pt')
    (out/'ariaes.bin').write_bytes(export(net,vocab))
    history=set(map(tuple,json.loads((parent/'inputs.json').read_bytes()))) if release else set()
    (out/'inputs.json').write_text(json.dumps(sorted(history|unique),separators=(',',':')))
    report.update(tokens=tokens,unique=len(unique),replacements=changed,max_norm=max(norms),clipped=sum(n>3 for n in norms),
                  median_norm=sorted(norms)[steps//2],sha256=digest(out/'ariaes.bin'),optimizer_sha256=digest(out/'state.pt'),
                  inputs_sha256=digest(out/'inputs.json'),seconds=round(time.monotonic()-start,3))
    (out/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print(out,report['curve'][-1],flush=True)
    return out

if __name__=='__main__':
    from versions import current
    active=current()
    if active.get('legacy'):
        align(ROOT/'runs'/sys.argv[1])
    else:
        if len(sys.argv)!=1:
            raise ValueError('continuation always starts from the promoted release')
        align(ROOT/'runs'/active['encoder'],active)
