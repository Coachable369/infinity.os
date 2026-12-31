"""CPU transfer training on procedural geometry with replay. No study records."""
import json
import os
import time
import numpy as np
import torch
from torch import nn
from versions import ROOT,paths,current,read
from view_train import shape,network,project
from core_train import digest

SEED=700391

# ------------------------=
# FUNC: rods
# DESC: Render disjoint bent paths under randomized axis permutations and variable surface lighting.
# ------------------=
def rods(seed,batches):
    rng=np.random.default_rng(seed)
    data=[]
    for _ in range(batches):
        length=int(rng.integers(6,15))
        parts=[]
        while sum(map(len,parts))<128:
            axis=rng.integers(3,size=(256,length))
            sign=rng.choice([-1,1],size=(256,length))
            for i in range(1,length):
                same=rng.random(256)<.52
                axis[:,i]=np.where(same,axis[:,i-1],(axis[:,i-1]+rng.integers(1,3,256))%3)
                sign[:,i]=np.where(same,sign[:,i-1],sign[:,i])
            p=np.cumsum(np.eye(3)[axis]*sign[:,:,None],axis=1)
            ids=np.sort(p@np.array([1,32,1024]),axis=1)
            parts.append(p[(np.diff(ids,axis=1)>0).all(1)])
        p=np.vstack(parts)[:128]
        a,b=project(p,rng),project(p,rng)
        # Antialiased and low-contrast inputs can lose one or both shade boundaries.
        for image in (a,b):
            discard=rng.random(len(image))<.45
            image[discard]=np.minimum(image[discard],rng.integers(1,3,(discard.sum(),1,1)))
        a,b=shape(a),shape(b)
        for j in (0,1):
            data.append(np.column_stack([abs(a-np.roll(b,j,axis=0)),np.full(len(a),1-j,dtype=np.float32)]))
    return torch.from_numpy(np.vstack(data))

# ------------------------=
# FUNC: train
# DESC: Continue the 0.5 perception model with replay and retain validation-selected CPU weights.
# ------------------=
def train():
    torch.set_num_threads(3)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    start=time.monotonic()
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    base,_=paths(current())
    prior=read(base/'core.json')['spatial']
    src=ROOT/'runs'/prior['build']
    if prior['format']!=2 or digest(src/'vision.bin')!=prior['sha256'] or digest(src/'state.pt')!=prior['optimizer_sha256']:
        raise ValueError('wrong spatial parent')
    old=torch.load(src/'state.pt',map_location='cpu',weights_only=True)
    model=network()
    model.load_state_dict(old['solid'])
    teacher=network()
    teacher.load_state_dict(old['solid'])
    teacher.requires_grad_(False)
    opt=torch.optim.AdamW(model.parameters())
    opt.load_state_dict(old['solid_optimizer'])
    from view_train import generate
    dev=rods(SEED+1,32)
    control=generate(SEED+2,16)
    data=rods(SEED+3,224)
    replay=generate(SEED+4,128)
    print('ready',len(data),len(replay),flush=True)
    loss=nn.BCEWithLogitsLoss()
    info=dict(device='cpu',build=out.name,seed=SEED,parent=prior['sha256'],format=3,distill=2.,
              train_3d=len(data),replay=len(replay),dev_3d=len(dev),control=len(control),curve=[],
              optimizer='AdamW resumed',steps=2400,batch=256)
    best=float('inf')
    for step in range(info['steps']+1):
        if step%200==0:
            with torch.no_grad():
                stats=[]
                for x in (dev,control):
                    z=model(x[:,:-1]).flatten()
                    stats.append((float(loss(z,x[:,-1])),int(((z>0)==x[:,-1]).sum())))
                info['curve'].append(dict(step=step,rods=stats[0],replay=stats[1]))
                value=stats[0][0]+stats[1][0]
                if value<best and all(stats[i][1]>=info['curve'][0][key][1] for i,key in enumerate(('rods','replay'))):
                    best=value
                    info['selected']=step
                    torch.save(dict(old,solid=model.state_dict(),solid_optimizer=opt.state_dict(),solid_rng=torch.get_rng_state()),out/'state.pt')
                    raw=(src/'vision.bin').read_bytes()
                    packed=torch.cat([p.flatten() for p in model.parameters()]).numpy().astype('<f4').tobytes()
                    (out/'vision.bin').write_bytes(b'ORBV03\0\0'+raw[8:8+4*37]+packed+raw[-4*36*36:])
        if step==info['steps']:
            break
        opt.param_groups[0]['lr']=.0015*(.999**step)
        batch=torch.cat([x[torch.randint(len(x),(n,))] for x,n in [(data,64),(replay,192)]])
        opt.zero_grad(set_to_none=True)
        scores=model(batch[:,:-1]).flatten()
        # Preserve existing answers on varied geometry, particularly near the decision boundary.
        previous=teacher(batch[64:,:-1]).flatten()
        cost=loss(scores,batch[:,-1])+2.*((scores[64:]-previous).square()/(1+previous.abs()*4)).mean()
        cost.backward()
        nn.utils.clip_grad_norm_(model.parameters(),3,error_if_nonfinite=True)
        opt.step()
    info.update(sha256=digest(out/'vision.bin'),optimizer_sha256=digest(out/'state.pt'),seconds=time.monotonic()-start)
    (out/'training.json').write_text(json.dumps(info,indent=2,allow_nan=False)+'\n')
    print(info['selected'],info['curve'][0],info['curve'][info['selected']//200])

if __name__=='__main__':
    train()
