"""Learn reusable order relations and a pose-invariant visual representation on CPU."""
from bench.archive_paths import run_file
import itertools
import json
import os
import random
import subprocess
import sys
import time
import numpy as np
import torch
from cognitive_bank import OFFSET, STRIDE, digest
from core_reasoning import fit
from versions import ROOT, current, paths, read

SEED=46203498

# ------------------------=
# FUNC: relations
# DESC: Encode order comparisons without carrying any numeric magnitude or input identity into the expert.
# ------------------=
def relations():
    rng=random.Random(SEED)
    rows=[]
    labels=[]
    sources=[]
    for i in range(24576):
        n=rng.randint(4,9)
        a=rng.choices(range(-18,19),k=n)
        local=bool(i%2)
        b=[x*3+17 for x in a]
        if local:
            for j in range(1,n):
                b[j]=b[j-1]+rng.randint(1,8)*int(np.sign(a[j]-a[j-1]))
        if i%4<2:
            for _ in range(rng.randint(1,3)):
                b[rng.randrange(n)]=rng.randint(-48,48)
        cmp=[(int(np.sign(a[j]-a[k])),int(np.sign(b[j]-b[k]))) for j in range(1,n)
             for k in range(j-1 if local else 0,j)]
        x=[0.]*128
        x[0]=1.
        for u,v in cmp:
            x[1+(u+1)*3+v+1]=1.
        rows.append(x)
        labels.append(int(all(u==v for u,v in cmp)))
        sources.append([n,int(local)]+a+[0]*(9-n)+b+[0]*(9-n))
    return torch.tensor(rows),torch.tensor(labels),torch.tensor(sources)

# ------------------------=
# FUNC: solids
# DESC: Enumerate self-avoiding jointed rods modulo rigid motion, leaving mirror images distinct.
# ------------------=
def solids():
    rotations=[]
    for perm in itertools.permutations(np.eye(3,dtype=int)):
        for signs in itertools.product([-1,1],repeat=3):
            m=np.array(perm)*signs
            if np.linalg.det(m)>0:
                rotations.append(m)
    groups={}
    for n in range(2,5):
        for lengths in itertools.product(range(1,4),repeat=n):
            if not 4<=sum(lengths)<=10:
                continue
            for tail in itertools.product(range(6),repeat=n-2):
                axes=[0,1,*tail]
                if any(a%3==b%3 for a,b in zip(axes,axes[1:])):
                    continue
                dirs=np.concatenate([np.eye(3,dtype=int),-np.eye(3,dtype=int)])
                pts=np.vstack([np.zeros((1,3),int),np.repeat(dirs[axes],lengths,axis=0).cumsum(0)])
                if np.sum((np.abs(pts[:,None]-pts).sum(2)==1))!=2*(len(pts)-1):
                    continue
                matrix=pts@np.array(rotations)
                keys=np.sort((matrix-matrix.min(1,keepdims=True))@[256,16,1],1)
                key=min(map(tuple,keys))
                groups[key]=pts
    return list(groups.values())

# ------------------------=
# FUNC: atlas
# DESC: Project the convex faces of each cube into binary occupancy words using proper rotations only.
# ------------------=
def atlas(models):
    from pose import cameras
    cams=cameras()
    normals=cams[:,:,::-1]*np.array([1,-1],dtype='f')
    half=np.abs(cams).sum(1)*.5
    radius=np.abs(cams@normals.transpose(0,2,1)).sum(1)*.5
    coords=(np.indices((12,12))[::-1].reshape(2,-1).T.astype('f')+.5)/12
    out=[]
    for i,pts in enumerate(models):
        uv=pts.astype('f')@cams
        lo,hi=uv.min(1)-half,uv.max(1)+half
        grid=lo[:,None]+coords*(hi-lo)[:,None]
        axis=normals.transpose(0,2,1)
        q=grid@axis
        c=uv@axis
        # Intersect three pairs of parallel half spaces, union over visible cubes.
        mask=np.zeros(q.shape[:2],bool)
        for j in range(len(pts)):
            face=np.ones_like(mask)
            for k in range(3):
                face&=np.abs(q[:,:,k]-c[:,j,k,None])<=radius[:,k,None]
            mask|=face
        packed=np.packbits(mask,axis=1,bitorder='little')
        out.append(packed)
        if i%100==0:
            print('projections',i,len(cams),flush=True)
    return np.stack(out)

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
    if read()['promoted']!='0.9.0' or not parent.startswith(b'ORBR07\0\0'):
        raise ValueError('expected promoted 0.9.0')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    state=torch.load(base/'state.pt',map_location='cpu',weights_only=True)
    counts=read(ROOT/'bench/results/standard/core.json')['route_tokens']
    reserved=set(meta['expert']['routes']+meta['concepts']['routes']+meta['fluid']['routes']+[meta['route']])
    route=min(set(range(512))-reserved,key=lambda i:(counts[i],i))
    subprocess.run(['cp']+(['-c'] if sys.platform=='darwin' else [])+[base/'core.bin',out/'core.bin'],check=True)
    with (out/'core.bin').open('r+b') as f:
        pos=OFFSET+STRIDE*route
        f.seek(pos)
        packed,save,log=fit(f.read(STRIDE),10,relations())
        f.seek(pos)
        f.write(packed)
        print(route,log['train'],log['curve'][0],log['curve'][log['selected']//20],flush=True)
        state['structure']={route:save}
        torch.save(state,out/'state.pt')
        models=solids()
        table=atlas(models)
        from structure_pack import package
        header=package(models,table,route)
        (out/'ariaes.bin').write_bytes(header+parent)
        backbone=digest(out/'ariaes.bin')
        f.seek(20)
        f.write(bytes.fromhex(backbone))
    meta.update(build=out.name,parent_sha256=entry['bank'],backbone_sha256=backbone,updated=1,
                sha256=digest(out/'core.bin'),optimizer_sha256=digest(out/'state.pt'),
                structure=dict(seed=SEED,optimizer='AdamW',routes=[route],training=[log],
                               shapes=len(models),poses=table.shape[1],offset=len(header)),
                seconds=time.monotonic()-start)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
