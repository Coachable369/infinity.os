"""Train only single-step neural set intersection. Compose recurrently at inference."""
from bench.archive_paths import run_file
import os
import random
import json
import subprocess
import sys
import time
import torch
from cognitive_bank import OFFSET, STRIDE, digest
from core_reasoning import fit
from versions import ROOT, current, paths, read

SEED=5936613

# ------------------------=
# FUNC: intersections
# DESC: Draw disjoint training and validation pairs of Boolean frontiers and incoming edge sets.
# ------------------=
def intersections():
    rng=random.Random(SEED)
    seen=set()
    while len(seen)<24576:
        states=[rng.randrange(3) for _ in range(12)]
        if len(seen)%2:
            for j in rng.sample(range(12),rng.randint(1,6)):
                states[j]=3
        seen.add(tuple(states))
    pairs=sorted(seen)
    rng.shuffle(pairs)
    p=torch.tensor(pairs)
    x=torch.zeros(len(p),128)
    x.scatter_(1,p+4*torch.arange(12),1.)
    return x,(p==3).any(1).long(),p.byte()

# ------------------------=
# FUNC: train
# DESC: Continue a low-use Q4 route and preserve all pre-existing routes and optimizer moments.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    start=time.monotonic()
    entry=current()
    base,model=paths(entry)
    meta=read(base/'core.json')
    for file,pin in [(run_file(model),entry['model']),(base/'core.bin',entry['bank']),
                     (base/'state.pt',entry['optimizer'])]:
        if digest(file)!=pin:
            raise ValueError('parent drift')
    parent=(run_file(model)).read_bytes()
    if read()['promoted']!='0.10.0' or not parent.startswith(b'ORBR08\0\0'):
        raise ValueError('expected promoted 0.10.0')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    state=torch.load(base/'state.pt',map_location='cpu',weights_only=True)
    counts=read(ROOT/'bench/results/standard/core.json')['route_tokens']
    reserved=set(meta['expert']['routes']+meta['concepts']['routes']+meta["structure"]["routes"]+meta["fluid"]['routes']+[meta['route']])
    route=min(set(range(512))-reserved,key=lambda i:(counts[i],i))
    subprocess.run(['cp']+(['-c'] if sys.platform=='darwin' else [])+[base/'core.bin',out/'core.bin'],check=True)
    with (out/'core.bin').open('r+b') as f:
        pos=OFFSET+STRIDE*route
        f.seek(pos)
        packed,save,log=fit(f.read(STRIDE),11,intersections())
        f.seek(pos)
        f.write(packed)
        print(route,log['train'],log['curve'][0],log['curve'][log['selected']//20],flush=True)
        state["walk"]={route:save}
        torch.save(state,out/'state.pt')
        from branches import pack
        header,branches=pack(route)
        (out/'ariaes.bin').write_bytes(header+parent)
        backbone=digest(out/'ariaes.bin')
        f.seek(20)
        f.write(bytes.fromhex(backbone))
    meta.update(build=out.name,parent_sha256=entry['bank'],backbone_sha256=backbone,updated=1,
                sha256=digest(out/'core.bin'),optimizer_sha256=digest(out/'state.pt'),
                walk=dict(seed=SEED,optimizer='AdamW',routes=[route],training=[log],
                               slots=12,branches=branches,offset=len(header)),
                seconds=time.monotonic()-start)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
