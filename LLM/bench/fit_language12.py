"""Train two compact heads. No evaluation labels, reference logits or study norms are inputs."""
from archive_paths import run_file
import hashlib
import json
import os
import time

import numpy as np
import torch

from language12 import SEED, FILES, normalized, table
from standard import ROOT, digest, seal
from simverb import PARENT, paths
from contextual import Encoder, encode, fit
from verbal import Lexicon

# ------------------------=
# FUNC: examples
# DESC: Partition by normalized premise and thin repeated premises before constructing feature matrices.
# ------------------=
def examples(task,blocked):
    source = 'snli-train' if task=='entails' else 'ecare-train'
    data = table(source)
    rng = np.random.default_rng(SEED)
    if task=='entails':
        data = data.take(rng.permutation(len(data))[:105000])
    seen = set()
    counts = [0,0,0]
    for row in data.to_pylist():
        p = row['premise']
        key = normalized(p)
        label = row['label']
        if label<0 or not key or key in blocked or key in seen:
            continue
        if task=='entails':
            if counts[label]>=(30000,15000,15000)[label] or not normalized(row['hypothesis']):
                continue
            item = ('entails',p,row['hypothesis'],'')
        else:
            item = (row['question'],p,row['choice1'],row['choice2'])
            if not all(map(normalized,item)):
                continue
        counts[label]+=1
        seen.add(key)
        valid = int(hashlib.sha256(key.encode()).hexdigest()[:8],16)%10==0
        yield item,int(label==0),valid

# ------------------------=
# FUNC: train
# DESC: Freeze selected CPU weights before scoring and retain hashes and validation traces for audit.
# ------------------=
def train():
    torch.set_num_threads(3)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,flush=True)
    blocked = set()
    for name in ('ecare-validation','snli-validation','piqa','rte','copa'):
        field = 'goal' if name=='piqa' else 'premise'
        blocked.update(map(normalized,table(name)[field].to_pylist()))
    enc = Encoder(Lexicon(run_file(paths(PARENT)[1]),PARENT['model']))
    blob = dict(parent=PARENT['model'],format=1)
    record = dict(build=folder.name,device='cpu',seed=SEED,files=FILES,parent=PARENT['model'],
                  exclusion=seal(sorted(blocked)),encoder=digest(ROOT/'contextual.py'))
    for task in ('event','entails'):
        start = time.monotonic()
        data = list(examples(task,blocked))
        print(task,len(data),flush=True)
        array = np.stack([encode(enc,*item) for item,_,_ in data])
        _,labels,dev = zip(*data)
        w,history = fit(array,labels,dev)
        blob[task] = w
        record[task] = dict(train=len(data)-sum(dev),dev=sum(dev),split=seal(data),
                            positive=sum(labels),epoch=w['epoch'],history=history,
                            parameters=sum(v.numel() for v in w['state'].values()),
                            seconds=time.monotonic()-start)
        print(record[task],flush=True)
        del array
    torch.save(blob,folder/'context.pt')
    record['weights'] = digest(folder/'context.pt')
    (folder/'fit.json').write_text(json.dumps(record,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train()
