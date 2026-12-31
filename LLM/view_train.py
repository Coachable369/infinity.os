"""Continue the CPU view model with new projected geometry, mixed topologies and cameras."""
import os
import time
import json
import numpy as np
import torch
from torch import nn
from spatial import project, descriptors, ROOT
from core_train import digest
from versions import current, paths

SEED=369541
BINS=8

# ------------------------=
# FUNC: shape
# DESC: Combine occupancy with radial distance, shape moments and silhouette chord distributions.
# ------------------=
def shape(view):
    mask=(view>0).astype(np.float32)
    n=mask.sum((1,2)).clip(1)
    cols=np.arange(12,dtype=np.float32)
    u,v=mask.sum(1),mask.sum(2)
    x=cols[None,None,:]-((u*cols).sum(1)/n)[:,None,None]
    y=cols[None,:,None]-((v*cols).sum(1)/n)[:,None,None]
    r2=x*x+y*y
    xx=(mask*x*x).sum((1,2))/n
    yy=(mask*y*y).sum((1,2))/n
    xy=(mask*x*y).sum((1,2))/n
    scale=np.maximum(xx+yy,1)
    props=[scale/32,np.sqrt((xx-yy)**2+4*xy**2)/scale]
    for k in range(BINS):
        props.append((mask*(r2<(k+1)*7)).sum((1,2))/n)
    lengths=np.sort(np.concatenate([u,v],axis=1),axis=1)
    props.extend(lengths.reshape(-1,6,4).mean(2).T/12)
    for d in (1,2,3,4,5,6,7,8):
        props.append(((mask[:,d:,d:]*mask[:,:-d,:-d]).sum((1,2))+
                      (mask[:,d:,:-d]*mask[:,:-d,d:]).sum((1,2)))/(2*n))
    return np.column_stack([descriptors(view),*props]).astype(np.float32)

# ------------------------=
# FUNC: generate
# DESC: Pair different views of one object with comparably sized negatives, never reading study shapes.
# ------------------=
def generate(seed,batches):
    rng=np.random.default_rng(seed)
    data=[]
    for i in range(batches):
        n=256
        k=int(rng.integers(5,16))
        steps=rng.integers(3,size=(n,k))
        sign=rng.choice([-1,1],size=(n,k))
        if i%4==0:
            for j in range(1,k):
                hold=rng.random(n)<.45
                sign[:,j]=np.where(hold,sign[:,j-1],sign[:,j])
                steps[:,j]=np.where(hold,steps[:,j-1],(steps[:,j-1]+rng.integers(1,3,n))%3)
        points=np.cumsum(np.eye(3)[steps]*sign[:,:,None],axis=1)
        if i%7==0:
            for j in range(3,k):
                points[:,j]=points[:,rng.integers(j)]+np.eye(3)[steps[:,j]]*sign[:,j,None]
        a,b=[shape(project(points,rng)) for _ in range(2)]
        for offset in (0,1):
            data.append(np.column_stack([np.abs(a-np.roll(b,offset,axis=0)),np.full(n,1-offset,dtype=np.float32)]))
    return torch.from_numpy(np.vstack(data))

# ------------------------=
# FUNC: network
# DESC: Map symmetric feature differences to a binary logit with fixed-size hidden activations.
# ------------------=
def network():
    return nn.Sequential(nn.Linear(37,48),nn.ReLU(),nn.Linear(48,1))

# ------------------------=
# FUNC: train
# DESC: Preserve the previous image and symbol heads and select by independent synthetic validation loss.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    start=time.monotonic()
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    release=current()
    base,_=paths(release)
    prior=json.loads((base/'core.json').read_bytes())['spatial']
    src=ROOT/'runs'/prior['build']
    if digest(src/'vision.bin')!=prior['sha256'] or digest(src/'state.pt')!=prior['optimizer_sha256']:
        raise ValueError('spatial source mismatch')
    old=torch.load(src/'state.pt',map_location='cpu',weights_only=True)
    model=network()
    with torch.no_grad():
        model[0].weight[:24].zero_()
        model[0].weight[:24,:13].copy_(old['solid']['0.weight'])
        model[0].bias[:24].copy_(old['solid']['0.bias'])
        model[2].weight[:,:24].copy_(old['solid']['2.weight'])
        model[2].weight[:,24:].zero_()
        model[2].bias.copy_(old['solid']['2.bias'])
    opt=torch.optim.AdamW(model.parameters(),lr=.006)
    dev=generate(SEED+3,32)
    data=generate(SEED+2,384)
    info=dict(device='cpu',build=out.name,seed=SEED,parent=prior['sha256'],format=2,
              train_seed=SEED+2,dev_seed=SEED+3,train_3d=len(data),dev_3d=len(dev),steps=6000,batch=256,curve=[],optimizer='AdamW, new moments for expanded head')
    print(out,flush=True)
    loss=nn.BCEWithLogitsLoss()
    best=float('inf')
    for step in range(info['steps']+1):
        if step%600==0:
            with torch.no_grad():
                pred=model(dev[:,:-1]).flatten()
                cost=float(loss(pred,dev[:,-1]))
                point=dict(step=step,dev_loss=cost,dev_correct=int(((pred>0)==dev[:,-1]).sum()))
                info['curve'].append(point)
                print(point,flush=True)
                if cost<best:
                    best=cost
                    info['selected']=step
                    state=dict(old,solid=model.state_dict(),solid_optimizer=opt.state_dict(),solid_rng=torch.get_rng_state())
                    torch.save(state,out/'state.pt')
                    raw=(src/'vision.bin').read_bytes()
                    packed=torch.cat([p.flatten() for p in model.parameters()]).numpy().astype('<f4').tobytes()
                    (out/'vision.bin').write_bytes(b'ORBV02\0\0'+raw[8:8+4*37]+packed+raw[-4*36*36:])
        if step==info['steps']:
            break
        batch=data[torch.randint(len(data),(256,))]
        opt.zero_grad(set_to_none=True)
        cost=loss(model(batch[:,:-1]).flatten(),batch[:,-1])
        cost.backward()
        nn.utils.clip_grad_norm_(model.parameters(),3,error_if_nonfinite=True)
        opt.step()
        opt.param_groups[0]['lr']*=.9995
    info.update(sha256=digest(out/'vision.bin'),optimizer_sha256=digest(out/'state.pt'),seconds=time.monotonic()-start)
    (out/'training.json').write_text(json.dumps(info,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
