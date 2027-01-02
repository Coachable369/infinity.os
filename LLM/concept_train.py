"""Train three Q4 experts on procedural examples and WordNet neighborhoods. No evaluation inputs."""
from bench.archive_paths import run_file
import os
import json
import random
import struct
import time
import zipfile
from collections import defaultdict

import torch
from core_reasoning import fit
from cognitive_bank import OFFSET,STRIDE,digest
from meaning_train import graph
from relations import ARCHIVE,SHA
from versions import current,paths,read,ROOT

SEED=618542

# ------------------------=
# FUNC: structure
# DESC: Learn equivalence across nonempty membership regions with different multiplicities and order.
# ------------------=
def structure(rng):
    vectors=[]
    labels=[]
    seen=set()
    while len(vectors)<4608:
        first=rng.randrange(8)
        second=first if len(labels)%2==0 else (first+rng.randrange(1,8))%8
        sizes=tuple(rng.randint(1,3) for _ in range(6))
        key=(first,second,sizes)
        if key in seen:
            continue
        seen.add(key)
        row=[]
        for mask,counts in [(first,sizes[:3]),(second,sizes[3:])]:
            for i,n in enumerate(counts):
                row.extend([float(n)/sum(counts),float((mask>>i)&1)])
        vectors.append([1.]+row+[0.]*115)
        labels.append(int(first==second))
    return torch.tensor(vectors),torch.tensor(labels),torch.tensor(vectors)[:,:13]

# ------------------------=
# FUNC: taxonomy
# DESC: Collect sibling examples from direct noun parents, keeping all members within the embedded vocabulary.
# ------------------=
def taxonomy(ids):
    if digest(ARCHIVE)!=SHA:
        raise ValueError('dictionary drift')
    families=defaultdict(set)
    with zipfile.ZipFile(ARCHIVE) as z:
        for line in z.read('wordnet/data.noun').decode('ascii').splitlines():
            if line.startswith(' '):
                continue
            fields=line.partition('|')[0].split()
            end=4+2*int(fields[3],16)
            terms=[ids[t.lower()] for t in fields[4:end:2] if t.lower() in ids]
            for j in range(end+1,end+1+4*int(fields[end]),4):
                if fields[j]=='@':
                    families[fields[j+1]].update(terms)
    return [sorted(v) for v in families.values() if 5<=len(v)<=60]

# ------------------------=
# FUNC: encode
# DESC: Share normalized products, vector coverage and evidence dispersion across relation tasks.
# ------------------=
def encode(tables,rows):
    x=torch.zeros(len(rows),128)
    x[:,0]=1.
    j=1
    for table in tables:
        vectors=table[rows]
        for i in range(rows.shape[1]):
            for k in range(i+1,rows.shape[1]):
                x[:,j]=(vectors[:,i]*vectors[:,k]).sum(1)*4
                j+=1
        for i in range(rows.shape[1]):
            x[:,j]=vectors[:,i].norm(dim=1)
            j+=1
        if rows.shape[1]==4:
            x[:,j:j+3]=x[:,j-10:j-7].sort(1).values
            j+=3
    return x

# ------------------------=
# FUNC: language
# DESC: Contrast lexical alternatives and infer categories from positive prototypes across distinct noun families.
# ------------------=
def language(rng,state):
    ids={w:i for i,w in enumerate(state['vocab'])}
    _,_,links,near,held,opposite=graph()
    forbidden={tuple(sorted((a,b))) for a,b in held}
    opposed=defaultdict(set)
    for a,b in opposite:
        if a in ids and b in ids:
            opposed[a].add(b)
    candidates=sorted((a,b) for a in links for b in links[a] if a<b and (a,b) not in forbidden)
    rng.shuffle(candidates)
    all_words=sorted(links)
    samples=[]
    labels=[]
    seen=set()
    for a,b in candidates:
        if rng.randrange(2):
            a,b=b,a
        c=rng.choice(sorted(opposed[a])) if opposed[a] and rng.randrange(2) else rng.choice(all_words)
        key=tuple(sorted((a,c)))
        if a==c or c in links[a] or c in near.get(a,()) or key in forbidden or key in seen:
            continue
        seen.add(key)
        yes=len(labels)%2==0
        samples.append([ids[a],ids[b if yes else c],ids[c if yes else b]])
        labels.append(int(yes))
        if len(labels)==24576:
            break
    tables=[(state[k]*127).round()/127 for k in ('table','vectors')]
    rows=torch.tensor(samples)
    yield encode(tables,rows),torch.tensor(labels),rows
    families=taxonomy(ids)
    rng.shuffle(families)
    if len(families)<300:
        raise ValueError('insufficient independent noun clusters')
    samples=[]
    labels=[]
    # Disjoint prototype families for calibration and optimization.
    for pool,n in [(families[:200],1536),(families[200:],24576)]:
        for i in range(n):
            family=rng.choice(pool)
            a,b,c,d=rng.sample(family,4)
            if i%2:
                while a in family:
                    a=rng.choice(rng.choice(pool))
            samples.append([a,b,c,d])
            labels.append(int(i%2==0))
    rows=torch.tensor(samples)
    yield encode(tables,rows),torch.tensor(labels),rows

# ------------------------=
# FUNC: train
# DESC: Start from the promoted bank and replace only the three fine-tuned matrices and their optimizer state.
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
    if not parent.startswith(b'ORBR05\0\0'):
        raise ValueError('expected 0.7 parent')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    state=torch.load(base/'state.pt',map_location='cpu',weights_only=True)
    dictionary=torch.load(src,map_location='cpu',weights_only=True)
    raw=bytearray((base/'core.bin').read_bytes())
    counts=read(ROOT/'bench/results/standard/core.json')['route_tokens']
    routes=sorted(set(range(512))-set(meta['expert']['routes'])-{meta['route']},key=lambda i:(counts[i],i))[:3]
    saved={}
    logs=[]
    import itertools
    for i,data in enumerate(itertools.chain([structure(rng)],language(rng,dictionary))):
        route=routes[i]
        pos=OFFSET+STRIDE*route
        packed,save,log=fit(raw[pos:pos+STRIDE],4+i,data)
        raw[pos:pos+STRIDE]=packed
        saved[route]=save
        logs.append(log)
        print(route,log['curve'][0],log['curve'][log['selected']//20],flush=True)
    state['concepts']=saved
    torch.save(state,out/'state.pt')
    (out/'ariaes.bin').write_bytes(struct.pack('<8s3I',b'ORBR06\0\0',*routes)+parent)
    backbone=digest(out/'ariaes.bin')
    raw[20:52]=bytes.fromhex(backbone)
    (out/'core.bin').write_bytes(raw)
    meta.update(build=out.name,parent_sha256=entry['bank'],backbone_sha256=backbone,updated=len(routes),
                sha256=digest(out/'core.bin'),optimizer_sha256=digest(out/'state.pt'),
                concepts=dict(seed=SEED,optimizer='AdamW',routes=routes,training=logs,wordnet=SHA),
                seconds=time.monotonic()-start)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
