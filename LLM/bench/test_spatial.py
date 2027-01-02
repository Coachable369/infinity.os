"""Independent native tests for a paired spatial checkpoint. No study items or respondents."""
from archive_paths import run_file
import json
import os
import random

import numpy as np
import torch
from standard import BIN, ROOT, probe, digest, read, pick
from spatial import project, descriptors

# ------------------------=
# FUNC: render
# DESC: Serialize generated camera observations without exposing their geometry or labels.
# ------------------=
def render(view,alphabet):
    return '/'.join(''.join(alphabet[i] for i in row) for row in view)

# ------------------------=
# FUNC: check
# DESC: Verify new pixel comparisons, changed label order, native projection scores and distraction transfer.
# ------------------=
def check(bank,model,previous,previous_model):
    meta=read(bank/'core.json')
    spec=meta['spatial']
    view=ROOT/'runs'/spec['build']
    if digest(view/'state.pt')!=spec['optimizer_sha256'] or digest(view/'vision.bin')!=spec['sha256']:
        raise ValueError('changed visual model')
    cmd=[BIN/'assess',run_file(model),bank/'core.bin',meta['sha256']]
    torch.set_num_threads(2)
    seed=40841175
    rng=np.random.default_rng(seed)
    text=random.Random(seed)
    prompts=[]
    labels=[]
    for i in range(128):
        a=rng.integers(0,2,(6,6))
        b=np.rot90(a,i%4)
        c=b.copy()
        c[i%6,(i//6)%6]^=1
        for image,positive in [(b,True),(c,False)]:
            for swapped in [True,False]:
                options='A) No B) Yes' if swapped else 'A) Yes B) No'
                prompts.append(f'Can I match these by rotating? {render(a,"01")} and {render(image,"01")}? {options}')
                labels.append(positive!=swapped)
    values=np.array(probe(cmd,'binary',prompts,1))
    if not np.all((values>0)==labels) or np.min(np.abs(values))<1.5:
        raise AssertionError('rotation or confidence drift')
    report=dict(build=bank.name,seed=seed,rotations=len(prompts))
    seq=[]
    for i in range(96):
        symbols=text.choices('013456789ABCD',k=40)
        symbols[i%40]='Z'
        for query in ['Z','X']:
            seq.append(f'Is {query} among {" ".join(symbols)}? A) Yes B) No')
    results=np.array(probe(cmd,'binary',seq,1))
    if not (np.all(results[::2]>1.5) and np.all(results[1::2]<-1.5)):
        raise AssertionError('visible list comparison drift')
    report.update(visible=len(seq))
    points=np.cumsum(rng.choice([-1,1],(256,9,1))*np.eye(3)[rng.integers(3,size=(256,9))],axis=1)
    a,b=project(points,rng),project(points,rng)
    b[1::2]=np.roll(b[1::2],1,axis=0)
    inputs=[f'Compare these rotated objects {render(x,".xyz")} and {render(y,".xyz")}? A) Yes B) No'
            for x,y in zip(a,b,strict=True)]
    raw=np.array(probe(cmd,'binary',inputs,1))
    features=descriptors
    if spec.get('format') in (2,3):
        from view_train import network as expanded, shape
        network=expanded()
        features=shape
    else:
        network=torch.nn.Sequential(torch.nn.Linear(13,24),torch.nn.ReLU(),torch.nn.Linear(24,1))
    network.load_state_dict(torch.load(view/'state.pt',map_location='cpu',weights_only=True)['solid'])
    with torch.no_grad():
        expected=network(torch.tensor(abs(features(a)-features(b)),dtype=torch.float32)).flatten().numpy()
    gap=float(np.max(abs(raw-expected)))
    if not gap<1e-5:
        raise AssertionError('native shaded representation drift')
    report.update(projections=len(raw),max_error=gap)
    truth=np.arange(len(raw))%2==0
    baseline=read(previous/'core.json')
    prior=probe([BIN/'assess',run_file(previous_model),previous/'core.bin',baseline['sha256']],'binary',inputs,1)
    report['prior_projection_correct']=sum(pick([v,0.])==1-int(y) for v,y in zip(prior,truth,strict=True))
    report['projection_correct']=sum(pick([v,0.])==1-int(y) for v,y in zip(raw,truth,strict=True))
    if report['projection_correct']<report['prior_projection_correct']:
        raise AssertionError(('projected view regression',report['prior_projection_correct'],report['projection_correct']))
    prompts=[]
    answers=[]
    for n in range(3,10):
        for _ in range(16):
            digits=text.choices('0123456789',k=n)
            delay=text.choices('abcdefghijklmnopqrstuvwxyz',k=text.choice([4,6,7,8]))
            for j,target in enumerate(digits):
                prompts.append(f'Store digits {" ".join(digits)}\tWait. {" ".join(delay)}\tNow which digit at {j+1}?')
                answers.append(int(target))
    report['delayed']={}
    for name,old,base in [('before',previous,previous_model),('after',bank,model)]:
        logits=probe([BIN/'assess',run_file(base),old/'core.bin',read(old/'core.json')['sha256']],'memory',prompts,10)
        predictions=[pick(logits[i:i+10]) for i in range(0,len(logits),10)]
        report['delayed'][name]=dict(build=old.name,n=len(answers),answered=sum(v>=0 for v in predictions),
                                    correct=sum(v==y for v,y in zip(predictions,answers,strict=True)))
    for metric in ['correct','answered']:
        if report['delayed']['after'][metric]<report['delayed']['before'][metric]:
            raise AssertionError('delayed transfer regression')
    return report

if __name__=='__main__':
    from versions import paths
    data=read(ROOT/'artifacts/versions.json')
    entry=data['versions'][data['promoted']]
    report=check(*paths(entry),*paths(data['versions'][entry['parent']]))
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    (folder/'transfer.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print(folder,report)
