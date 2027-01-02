"""Train native CPU heads from the promoted model. No benchmark data or keys."""
import json
import os
import struct
import time
from pathlib import Path

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F
from core_train import digest
from versions import ROOT, paths, read
from meaning_train import graph
from handwriting import FILES, digits

SEED=719963
GLOVE=Path('build/ariaes/glove200.txt')
GLOVE_SHA='18870b0a7516e4a72b44d3c226c242d2d846008967d8ce40b94c723a94d1a32b'

# ------------------------=
# FUNC: image_net
# DESC: Return the fixed feed-forward network used by both export and parity tests.
# ------------------=
def image_net():
    return nn.Sequential(nn.Linear(196,128),nn.ReLU(),nn.Linear(128,64),nn.ReLU(),nn.Linear(64,10))

# ------------------------=
# FUNC: fit_images
# DESC: Train ten-way classification from grayscale inputs with a separate validation partition.
# ------------------=
def fit_images(out):
    x,y=digits('train')
    x=torch.tensor(x,dtype=torch.float32).flatten(1)/15
    y=torch.tensor(y,dtype=torch.long)
    net=image_net()
    opt=torch.optim.AdamW(net.parameters(),lr=.003)
    curve=[]
    best=float('inf')
    for epoch in range(16):
        if epoch==11:
            opt.param_groups[0]['lr']=.0007
        for batch in torch.randperm(55000).split(256):
            opt.zero_grad(set_to_none=True)
            pixels=x[batch]
            pred=net((pixels+.05*torch.randn_like(pixels)).clamp(0,1))
            loss=F.cross_entropy(pred,y[batch])
            if not torch.isfinite(loss):
                raise ValueError('nonfinite visual loss')
            loss.backward()
            opt.step()
        with torch.no_grad():
            pred=net(x[55000:])
            loss=float(F.cross_entropy(pred,y[55000:]))
            curve.append(dict(epoch=epoch+1,loss=loss,correct=int((pred.argmax(1)==y[55000:]).sum())))
            if loss<best:
                best=loss
                selected=epoch+1
                torch.save(dict(image=net.state_dict(),optimizer=opt.state_dict(),rng=torch.get_rng_state()),out/'meaning.pt')
    net.load_state_dict(torch.load(out/'meaning.pt',weights_only=True,map_location='cpu')['image'])
    return net,dict(train=55000,validation=5000,selected=selected,curve=curve,
                    sources={k:v for k,v in FILES.items() if k.startswith('train')})

# ------------------------=
# FUNC: fit_relations
# DESC: Learn from symmetric pairwise equality evidence, with train lengths distinct from the benchmark.
# ------------------=
def fit_relations():
    parts=[]
    for length in (4,5,6,11,12,16):
        a=torch.randint(0,4,(3000,length))
        b=a.clone()
        b[1::2]=b[1::2].gather(1,torch.rand(1500,length).argsort(1))
        # Independent canonical partition keys determine training labels.
        keys=[]
        for rows in (a,b):
            keys.append(torch.stack([(rows==rows[:,j:j+1]).long().argmax(1) for j in range(length)],1))
        target=(keys[0]==keys[1]).all(1)
        left=(a[:,:,None]==a[:,None,:]).float()
        right=(b[:,:,None]==b[:,None,:]).float()
        # The comparison layer learns which relation pairs contradict a single renaming.
        parts.append((torch.stack([left,right],3).flatten(1,2),target.float()))
    net=nn.Sequential(nn.Linear(2,8),nn.Tanh(),nn.Linear(8,1))
    opt=torch.optim.Adam(net.parameters(),lr=.04)
    for step in range(600):
        x,y=parts[step%len(parts)]
        i=torch.randint(len(y),(128,))
        cells=net(x[i]).squeeze(-1)
        aligned=(x[i,:,0]==x[i,:,1]).float()
        loss=F.binary_cross_entropy_with_logits(cells.amin(1),y[i])+F.binary_cross_entropy_with_logits(cells,aligned)
        opt.zero_grad()
        loss.backward()
        opt.step()
    with torch.no_grad():
        table=net(torch.tensor([[0.,0.],[0.,1.],[1.,0.],[1.,1.]])).flatten()
        if not (table[[0,3]].min()>1 and table[[1,2]].max()<-1):
            raise ValueError('unstable comparison layer')
    return table,dict(n=sum(len(y) for x,y in parts),steps=600,loss=loss.item(),pooled_logits=table.tolist()),net,opt

# ------------------------=
# FUNC: context
# DESC: Suppress common directions and calibrate discriminative similarity on dictionary edges only.
# ------------------=
def context(old,prior):
    if digest(GLOVE)!=GLOVE_SHA:
        raise ValueError('unknown vector source')
    vocab=old['vocab']
    ids={w:i for i,w in enumerate(vocab)}
    raw=np.zeros((len(ids),200),dtype=np.float32)
    with GLOVE.open() as f:
        for line in f:
            word,values=line.split(' ',1)
            if word in ids:
                raw[ids[word]]=np.fromstring(values,dtype=np.float32,sep=' ')
    vectors=torch.from_numpy(raw)
    present=vectors.norm(dim=1)>0
    centered=vectors[present]-vectors[present].mean(0)
    _,basis=torch.linalg.eigh(centered.T@centered)
    axes=basis[:,-2:]
    vectors[present]=F.normalize(centered-(centered@axes)@axes.T)
    _,_,links,_,held,opp=graph()
    a,b=torch.tensor([(ids[x],ids[y]) for x in sorted(links) for y in sorted(links[x])]).T
    neighbors=torch.zeros_like(vectors).index_add_(0,a,vectors[b])
    vectors=F.normalize(vectors+.3*F.normalize(neighbors))
    pos=torch.tensor([(ids[x],ids[y]) for x,y in held if present[ids[x]] and present[ids[y]]])
    neg=torch.tensor([(ids[x],ids[y]) for x,y in opp if x in ids and y in ids and present[ids[x]] and present[ids[y]]])
    x,y=pos.T
    u,v=neg.T
    true=(vectors[x]*vectors[y]).sum(1)
    # Hard negatives include opposites and the nearest of eight distractors.
    false=torch.stack([(vectors[x]*vectors[y.roll(i)]).sum(1) for i in range(1,9)]).amax(0)
    hard=(vectors[u]*vectors[v]).sum(1)
    curve=[]
    for t in range(10,66):
        cut=t/100
        recall=float((true>cut).float().mean())
        specificity=float((false<cut).float().mean())
        reject=float((hard<cut).float().mean())
        curve.append(dict(cut=cut,recall=recall,specificity=specificity,reject=reject,
                          score=recall*.5+specificity*.35+reject*.15))
    # The richer space can reject more false matches at the expense of lost senses.
    # Keep recall and antonym rejection at least as high as the deployed dictionary calibration.
    baseline=next(v for v in prior['curve'] if v['cut']==prior['cut'])
    feasible=[v for v in curve if v['recall']>=baseline['recall'] and v['reject']>=baseline['antonym']]
    if not feasible:
        raise ValueError('dictionary calibration regression')
    selected=max(feasible,key=lambda v:v['score'])
    return vectors,dict(glove=GLOVE_SHA,selected=selected,curve=curve,baseline=baseline,positives=len(x),opposites=len(u))

# ------------------------=
# FUNC: train
# DESC: Preserve the 0.4.0 dictionary and solid operator, attaching learned discriminators.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    start=time.monotonic()
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    base,_=paths(read()['versions']['0.4.0'])
    prior=read(base/'core.json')['language']
    src=ROOT/'runs'/prior['build']
    if digest(src/'meaning.pt')!=prior['optimizer_sha256']:
        raise ValueError('changed parent')
    old=torch.load(src/'meaning.pt',map_location='cpu',weights_only=True)
    model,image=fit_images(out)
    print('visual',image['selected'],image['curve'][-1],flush=True)
    table,relations,net,opt=fit_relations()
    vectors,language=context(old,prior)
    state=torch.load(out/'meaning.pt',map_location='cpu',weights_only=True)
    state.update(relation=net.state_dict(),relation_optimizer=opt.state_dict(),relation_rng=torch.get_rng_state(),
                 vectors=vectors,vocab=old['vocab'],table=old['table'],solid=old['solid'])
    torch.save(state,out/'meaning.pt')
    solid=prior['solid']
    encoded=(torch.cat([old['table'],vectors],1)*127).round().to(torch.int8).numpy()
    with (out/'meaning.bin').open('wb') as f:
        f.write(struct.pack('<8sIfff',b'ORBL03\0\0',len(encoded),language['selected']['cut'],solid['weight'],solid['bias']))
        f.write(torch.cat([table,*[p.detach().flatten() for p in model.parameters()]]).numpy().astype('<f4').tobytes())
        for word,row in zip(old['vocab'],encoded,strict=True):
            f.write(word.encode().ljust(24,b'\0')+row.tobytes())
    record=dict(device='cpu',build=out.name,parent=prior['sha256'],vocab=len(encoded),seed=SEED,
                optimizer_sha256=digest(out/'meaning.pt'),sha256=digest(out/'meaning.bin'),
                image=image,relations=relations,context=language,seconds=time.monotonic()-start)
    (out/'training.json').write_text(json.dumps(record,indent=2,allow_nan=False)+'\n')
    print(relations,language['selected'],record['seconds'])

if __name__=='__main__':
    train()
