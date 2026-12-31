"""CPU-only training on procedural views and symbol lists. No assessment data or keys."""
import hashlib
import json
import os
import time
from pathlib import Path
import numpy as np
import torch
from torch import nn

ROOT = Path(__file__).resolve().parent
SEED = 137009
ALPHABET = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ'

# ------------------------=
# FUNC: project
# DESC: Cast orthographic rays through randomly oriented voxel chains and quantize visible face normals.
# ------------------=
def project(points,rng):
    n=len(points)
    yaw=rng.uniform(.35,1.2,n)
    pitch=rng.uniform(.32,.88,n)
    u=np.stack([np.cos(yaw),np.sin(yaw),np.zeros(n)],1)
    w=np.stack([-np.sin(yaw)*np.cos(pitch),np.cos(yaw)*np.cos(pitch),np.sin(pitch)],1)
    basis=np.stack([u,np.cross(w,u),w],1)
    order=rng.random((n,3)).argsort(1)
    basis=np.take_along_axis(basis,order[:,None,:],axis=2)
    basis*=rng.choice([-1,1],(n,1,3))
    basis[:,2]*=np.sign(np.linalg.det(basis))[:,None]
    uv=points@basis[:,:2].transpose(0,2,1)
    half=.5*np.abs(basis[:,:2]).sum(-1)
    lo,hi=uv.min(1)-half,uv.max(1)+half
    grid=(np.indices((12,12))[::-1].reshape(2,-1).T+.5)/12
    origins=(lo[:,None]+grid*(hi-lo)[:,None])@basis[:,:2]
    delta=points[:,None]-origins[:,:,None]
    ray=basis[:,None,None,2]
    near=delta/ray-.5/np.abs(ray)
    far=delta/ray+.5/np.abs(ray)
    depth=np.where(near.max(-1)<=far.min(-1),near.max(-1),np.inf)
    face=near.argmax(-1)
    visible=np.take_along_axis(face,depth.argmin(-1)[...,None],axis=-1)[...,0]
    light=np.abs(basis[:,2]).argsort(1).argsort(1)+1
    return np.where(np.isfinite(depth.min(-1)),np.take_along_axis(light,visible,axis=1),0).reshape(-1,12,12)

# ------------------------=
# FUNC: descriptors
# DESC: Summarize silhouette, edge, shading and spatial autocorrelation independently of orientation.
# ------------------=
def descriptors(view):
    mask=(view>0).astype(np.float32)
    padded=np.pad(mask,((0,0),(1,1),(1,1)))
    edges=sum(np.abs(np.diff(padded,axis=i)).sum((1,2)) for i in (1,2))
    features=[mask.sum((1,2))/144,edges/100]
    for d in [1,2,3,4,5,6,8,10]:
        features.append(((mask[:,d:]*mask[:,:-d]).sum((1,2))+(mask[:,:,d:]*mask[:,:,:-d]).sum((1,2)))/288)
    features.extend(np.sort(np.stack([(view==i).mean((1,2)) for i in [1,2,3]]),axis=0))
    return np.stack(features,1)

# ------------------------=
# FUNC: pairs
# DESC: Form same-shape and different-shape pairs with equal cube counts and independent cameras.
# ------------------=
def pairs(rng,count):
    rows=[]
    for _ in range(count//128):
        size=int(rng.integers(6,13))
        chains=[]
        while len(chains)<128:
            chain=[np.zeros(3)]
            axis=-1
            while len(chain)<size:
                axis=int(rng.choice([a for a in range(3) if a!=axis]))
                step=np.eye(3)[axis]*rng.choice([-1,1])
                for _ in range(min(int(rng.integers(1,4)),size-len(chain))):
                    chain.append(chain[-1]+step)
            if len(set(map(tuple,chain)))==size:
                chains.append(chain)
        points=np.array(chains)
        left=project(points,rng)
        right=project(points,rng)
        a,b=descriptors(left),descriptors(right)
        rows.append(np.concatenate([np.abs(a-b),np.ones((128,1))],1))
        rows.append(np.concatenate([np.abs(a-np.roll(b,1,axis=0)),np.zeros((128,1))],1))
    return torch.tensor(np.vstack(rows),dtype=torch.float32)

# ------------------------=
# FUNC: train
# DESC: Learn rotation-pooled comparison, projected shape compatibility and attention over visible symbols.
# ------------------=
def train():
    torch.set_num_threads(3)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    start=time.monotonic()
    print(out,flush=True)
    plane=nn.Linear(36,1)
    solid=nn.Sequential(nn.Linear(13,24),nn.ReLU(),nn.Linear(24,1))
    symbols=nn.Embedding(len(ALPHABET),16)
    offset=nn.Parameter(torch.zeros(1))
    adam=torch.optim.Adam([{'params':plane.parameters(),'lr':.09},{'params':solid.parameters(),'lr':.005},
                           {'params':[symbols.weight,offset],'lr':.06}])
    data=pairs(np.random.default_rng(SEED),8192)
    dev=pairs(np.random.default_rng(SEED+1),1024)
    report=dict(device='cpu',seed=SEED,build=out.name,train_3d=len(data),dev_3d=len(dev),
                steps=800,batch=128,curve=[],features_sha256=hashlib.sha256(data.numpy().tobytes()).hexdigest())
    for step in range(800):
        x=torch.randint(2,(128,6,6)).float()
        choices=torch.stack([x.rot90(i,(1,2)) for i in range(4)],1)
        z=choices[torch.arange(128),torch.randint(4,(128,))].reshape(128,36)
        z[64:96]=x[64:96].flip(1).flatten(1)
        flip=torch.randint(36,(32,))
        z[torch.arange(96,128),flip]=1-z[torch.arange(96,128),flip]
        deltas=(choices.flatten(2)-z[:,None]).square()
        p=plane(deltas).amax(1).flatten()
        y=(deltas.sum(-1).amin(1)==0).float()
        seq=torch.randint(36,(128,4+step%24))
        q=torch.randint(36,(128,1))
        q[:48]=seq[:48,:1]
        logits=(symbols(seq)*symbols(q)).sum(-1).amax(1)-offset
        targets=(seq==q).any(1).float()
        batch=data[torch.randint(len(data),(128,))]
        loss=sum(nn.functional.binary_cross_entropy_with_logits(a,b) for a,b in [
            (p,y),(logits,targets),(solid(batch[:,:-1]).flatten(),batch[:,-1])])
        adam.zero_grad(set_to_none=True)
        loss.backward()
        torch.nn.utils.clip_grad_norm_([p for g in adam.param_groups for p in g['params']],5,error_if_nonfinite=True)
        adam.step()
        if (step+1)%200==0:
            with torch.no_grad():
                pred=solid(dev[:,:-1]).flatten()
                report['curve'].append(dict(step=step+1,dev_correct=int(((pred>0)==dev[:,-1]).sum()),
                    dev_loss=float(nn.functional.binary_cross_entropy_with_logits(pred,dev[:,-1]))))
    with torch.no_grad():
        matrix=symbols.weight@symbols.weight.T-offset
        if not torch.equal(matrix>1.5,torch.eye(36,dtype=torch.bool)) or (matrix.abs().min()<1.5 or
            plane.bias.item()<1.5 or float(plane.weight.max()+plane.bias)>-1.5):
            raise ValueError('insufficient match separation')
        packed=torch.cat([p.flatten() for p in [*plane.parameters(),*solid.parameters(),matrix]])
        (out/'vision.bin').write_bytes(b'ORBV01\0\0'+packed.numpy().astype('<f4').tobytes())
    torch.save(dict(plane=plane.state_dict(),solid=solid.state_dict(),symbols=symbols.state_dict(),
               offset=offset.detach(),optimizer=adam.state_dict(),rng=torch.get_rng_state()),out/'state.pt')
    report.update(seconds=round(time.monotonic()-start,3),sha256=hashlib.sha256((out/'vision.bin').read_bytes()).hexdigest(),
                  optimizer_sha256=hashlib.sha256((out/'state.pt').read_bytes()).hexdigest())
    (out/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print(report)

if __name__=='__main__':
    train()
