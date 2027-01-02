"""Continue Ariaes 0.8 on abstract relations and word contrasts with resident Q4 experts."""
from bench.archive_paths import run_file
import hashlib
import json
import os
import random
import struct
import subprocess
import sys
import time

import torch
from cognitive_bank import OFFSET, STRIDE, digest
from core_reasoning import fit
from meaning_train import graph
from versions import ROOT, current, paths, read

SEED=610179

# ------------------------=
# FUNC: mappings
# DESC: Learn whether two permutations agree using pooled relative displacement features.
# ------------------=
def mappings(rng):
    rows=[]
    labels=[]
    seen=set()
    while len(rows)<13824:
        n=5 if len(rows)<1536 else 6
        a=rng.sample(range(n),n)
        b=a.copy()
        if len(rows)%2:
            rng.shuffle(b)
            if a==b:
                continue
        # Multiple alphabets share a permutation. Split validation by length.
        key=tuple(rng.sample(range(36),n)+a+b)
        if key in seen:
            continue
        seen.add(key)
        rows.append(key+(-1,)*(18-3*n))
        labels.append(int(a==b))
    x=torch.zeros(len(rows),128)
    x[:,0]=1
    for i,row in enumerate(rows):
        n=5 if row[-1]<0 else 6
        for a,b in zip(row[n:2*n],row[2*n:3*n]):
            x[i,1+min(4,abs(a-b))]=1
    return x,torch.tensor(labels),torch.tensor(rows)

# ------------------------=
# FUNC: series
# DESC: Learn rule consistency from lagged differences, second differences and geometric changes.
# ------------------=
def series(rng):
    seen=set()
    rows=[]
    labels=[]
    features=[]
    while len(rows)<19968:
        a=rng.randrange(-80,81)
        b,c=rng.sample([-6,-5,-4,-3,-2,-1,1,2,3,4,5,6],2)
        n=rng.choice([6,7,8])
        family=rng.randrange(4)
        s=[a]
        for i in range(n):
            s.append([s[-1]+b,s[-1]+b+i*c,s[-1]+(c if i%2 else b),s[-1]*(2 if b>0 else -2)][family])
        yes=len(rows)%2==0
        if not yes:
            s[-1]+=rng.choice([-4,-2,-1,1,2,4])
        if tuple(s) in seen:
            continue
        seen.add(tuple(s))
        d=[b-a for a,b in zip(s,s[1:])]
        r=[b-a for a,b in zip(d,d[1:])]
        t=[b-a for a,b in zip(d,d[2:])]
        g=[b*b-a*c for a,b,c in zip(s,s[1:],s[2:])]
        row=[1.]
        for seq in (r,[b-a for a,b in zip(r,r[1:])],t,g):
            row.extend((float(not any(seq[:-1])),float(seq[-1]==0)))
        features.append(row+[0.]*119)
        labels.append(int(yes))
        rows.append(s+[None]*(9-len(s)))
    return torch.tensor(features),torch.tensor(labels),torch.tensor([[a or 0 for a in s] for s in rows])

# ------------------------=
# FUNC: contrasts
# DESC: Distinguish opposites from similar senses and unrelated examples with frozen lexical vectors.
# ------------------=
def contrasts(rng,state):
    _,_,links,_,_,opp=graph()
    ids={w:i for i,w in enumerate(state['vocab'])}
    same={tuple(sorted((a,b))) for a in links for b in links[a]}
    opposite={tuple(sorted(p)) for p in opp}
    from concept_train import taxonomy
    families=taxonomy(ids)
    extra=set()
    vocab=state['vocab']
    while len(extra)<12000:
        i,j=rng.sample(rng.choice(families) if rng.randrange(2) else range(len(vocab)),2)
        pair=tuple(sorted((vocab[i],vocab[j])))
        if pair not in opposite:
            extra.add(pair)
    exclusions=ROOT/'bench/results/contrast-exclusion.json'
    if digest(exclusions)!='b9fd6824470c3a43c0013bb6e31a13a53e25c3b28dfb7af5a02c9ab182a959a9':
        raise ValueError('changed lexical exclusion list')
    reserved=set(read(exclusions))
    rows=[]
    labels=[]
    for label,pool in ((0,same-opposite),(1,opposite-same),(0,extra-same)):
        selected=[(ids[a],ids[b]) for a,b in sorted(pool) if a in ids and b in ids and a!=b
                  and (signature:=hashlib.sha256((a+' '+b).encode())).digest()[0]>=32
                  and signature.hexdigest() not in reserved]
        rng.shuffle(selected)
        selected=selected[:9000]
        rows.extend(selected)
        labels.extend([label]*len(selected))
    order=torch.randperm(len(rows))
    rows=torch.tensor(rows)[order]
    a,b=rows.T
    x=torch.zeros(len(rows),128)
    x[:,0]=1.
    for i,table in enumerate(('table','vectors')):
        v=(state[table]*127).round()/127
        u,w=v[a],v[b]
        x[:,1+i]=(u*w).sum(1)
        x[:,3+i]=(u-w).abs().sum(1)/16
        x[:,5+i]=u.norm(dim=1)*w.norm(dim=1)
    x[:,8:108]=(u*w).reshape(len(a),100,2).sum(2)*4
    return x,torch.tensor(labels)[order],rows

# ------------------------=
# FUNC: train
# DESC: Verify the promoted checkpoint, update three disjoint experts and preserve earlier state.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    rng=random.Random(SEED)
    start=time.monotonic()
    entry=current()
    base,model=paths(entry)
    meta=read(base/'core.json')
    src=ROOT/'runs'/meta['language']['build']/'meaning.pt'
    for file,pin in [(run_file(model),entry['model']),(base/'core.bin',entry['bank']),
                     (base/'state.pt',entry['optimizer']),(src,meta['language']['optimizer_sha256'])]:
        if digest(file)!=pin:
            raise ValueError('parent drift')
    parent=(run_file(model)).read_bytes()
    if read()['promoted']!='0.8.0' or not parent.startswith(b'ORBR06\0\0'):
        raise ValueError('expected promoted 0.8.0')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    state=torch.load(base/'state.pt',map_location='cpu',weights_only=True)
    dictionary=torch.load(src,map_location='cpu',weights_only=True)
    counts=read(ROOT/'bench/results/standard/core.json')['route_tokens']
    reserved=set(meta['expert']['routes']+meta['concepts']['routes']+[meta['route']])
    routes=sorted(set(range(512))-reserved,key=lambda i:(counts[i],i))[:3]
    saved={}
    logs=[]
    subprocess.run(['cp']+(['-c'] if sys.platform=='darwin' else [])+[base/'core.bin',out/'core.bin'],check=True)
    with (out/'core.bin').open('r+b') as f:
        for i,data in enumerate((mappings(rng),series(rng),contrasts(rng,dictionary))):
            route=routes[i]
            pos=OFFSET+STRIDE*route
            f.seek(pos)
            packed,save,log=fit(f.read(STRIDE),7+i,data)
            f.seek(pos)
            f.write(packed)
            saved[route]=save
            logs.append(log)
            print(route,log['train'],log['curve'][0],log['curve'][log['selected']//20],flush=True)
        state['fluid']=saved
        torch.save(state,out/'state.pt')
        (out/'ariaes.bin').write_bytes(struct.pack('<8s3I',b'ORBR07\0\0',*routes)+parent)
        backbone=digest(out/'ariaes.bin')
        f.seek(20)
        f.write(bytes.fromhex(backbone))
    meta.update(build=out.name,parent_sha256=entry['bank'],backbone_sha256=backbone,updated=len(routes),
                sha256=digest(out/'core.bin'),optimizer_sha256=digest(out/'state.pt'),
                fluid=dict(seed=SEED,optimizer='AdamW',routes=routes,training=logs),
                seconds=time.monotonic()-start)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
