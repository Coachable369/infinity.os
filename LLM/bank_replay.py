"""Continue existing quantized weights on verified CPU replay, accepting each route on calibration only."""
from bench.archive_paths import run_file
import json
import os
import sys
import time
import torch
from torch.nn import functional as F
from versions import current, paths, ROOT, read
from cognitive_bank import OFFSET, STRIDE, UP, HIDDEN, WIDTH, EXPERTS, unpack, adapt, features, assign, backbone, digest
from cognition import fingerprint
from recall import continuation
from transfer_curriculum import expand

# ------------------------=
# FUNC: replay
# DESC: Fit both dense matrices per general route and retain the exact parent bytes when validation deteriorates.
# ------------------=
def replay(preserve=()):
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.manual_seed(812721)
    torch.use_deterministic_algorithms(True)
    start=time.monotonic()
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    parent=current()
    bank,model=paths(parent)
    meta=read(bank/'core.json')
    if digest(bank/'core.bin')!=parent['bank'] or digest(run_file(model))!=parent['model']:
        raise ValueError('parent changed')
    prior=memoryview((bank/'core.bin').read_bytes())
    _,vocab,_,corpus,_,cal=continuation()
    if expand(vocab,corpus,cal)!=meta['extra'] or fingerprint(corpus)!=meta['train_sha256']:
        raise ValueError('replay mismatch')
    path=ROOT/'artifacts/recall/ariaes.bin'
    if (run_file(model)).read_bytes()[40:40+path.stat().st_size]!=path.read_bytes():
        raise ValueError('wrong backbone')
    net=backbone(vocab,path)
    rows=[r for g,group in corpus.items() if g!='image' for r in group]
    x,y=features(net,rows)
    a,b=features(net,cal)
    centers=torch.frombuffer(bytearray(prior[52:OFFSET]),dtype=torch.float32).reshape(EXPERTS,WIDTH)
    ids=assign(x,centers)
    routes=assign(a,centers)
    order=torch.argsort(ids).split(ids.bincount(minlength=EXPERTS).tolist())
    counts=read(ROOT/'bench/results/standard/core.json')['route_tokens']
    reserved=sorted((j for j in range(EXPERTS) if j!=meta['route']),key=counts.__getitem__)[:4]
    if not set(preserve).issubset(set(range(EXPERTS))-set(reserved)-{meta['route']}):
        raise ValueError('invalid retained routes')
    log=dict(device='cpu',parent=parent['bank'],seed=812721,build=out.name,reserved=reserved,training_examples=len(rows),
             train_tokens=len(y),calibration_tokens=len(b),optimizer='AdamW, fresh moments for replay',updated=[],before=[0.,0],after=[0.,0])
    print('CPU replay',len(y),len(b),reserved,flush=True)
    with (out/'core.bin').open('wb') as f:
        f.write(prior[:OFFSET])
        for j,idx in enumerate(order):
            pos=OFFSET+j*STRIDE
            raw=prior[pos:pos+STRIDE]
            val=routes==j
            if j in reserved or j==meta['route'] or not val.any():
                f.write(raw)
                continue
            u=unpack(raw,HIDDEN,WIDTH)
            d=unpack(raw[UP:],WIDTH,HIDDEN)
            packed,v,e=adapt(raw,x[idx],y[idx],net.output,1)
            scores=[]
            for up,down in [(u,d),(v,e)]:
                logits=net.output(a[val]+F.relu(a[val]@up.T)@down.T)
                scores.append([float(F.cross_entropy(logits,b[val],reduction='sum')),int((logits.argmax(1)==b[val]).sum())])
            old,new=scores
            if j not in preserve and new[0]<old[0] and new[1]>=old[1]:
                log['updated'].append(j)
                f.write(packed)
            else:
                new=old
                f.write(raw)
            for label,values in [('before',old),('after',new)]:
                for i,t in enumerate(values):
                    log[label][i]+=t
            if j%100==0:
                print(j,len(log['updated']),round(time.monotonic()-start),flush=True)
        f.write(prior[-4:])
    log.update(seconds=time.monotonic()-start,sha256=digest(out/'core.bin'),preserved=sorted(set(preserve)),
               evaluated=int(sum(int((routes==j).sum()) for j in range(EXPERTS) if j not in reserved and j!=meta['route'])))
    (out/'replay.json').write_text(json.dumps(log,indent=2,allow_nan=False)+'\n')
    print(len(log['updated']),log['before'],log['after'],log['seconds'])

if __name__=='__main__':
    replay([int(v) for v in sys.argv[1:]])
