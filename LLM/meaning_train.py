"""CPU lexical representation learning from dictionary sense neighborhoods and existing training chains."""
import os
import json
import struct
import random
import time
import zipfile
from collections import defaultdict
import sys
import torch
from torch.nn import functional as F
from reason_train import LINKS, ROOT, digest
from relations import ARCHIVE, SHA

SEED=619807
WIDTH=96

# ------------------------=
# FUNC: graph
# DESC: Read only the pinned dictionary and existing adjacent training links, reserving unseen edges for validation.
# ------------------=
def graph():
    if digest(ARCHIVE)!=SHA:
        raise ValueError('unexpected dictionary')
    rng=random.Random(SEED)
    links=defaultdict(set)
    near=defaultdict(set)
    held=[]
    negatives=[]
    with zipfile.ZipFile(ARCHIVE) as archive:
        for pos in ['noun','verb','adj','adv']:
            senses={}
            edges=[]
            for raw in archive.read('wordnet/data.'+pos).decode('ascii').splitlines():
                if raw.startswith(' '):
                    continue
                f=raw.split('|')[0].split()
                end=4+2*int(f[3],16)
                names=sorted({w.split('(')[0].lower() for w in f[4:end:2] if w.split('(')[0].isalpha() and 2<=len(w)<=24})
                senses[f[0]]=names
                for j in range(end+1,end+1+4*int(f[end]),4):
                    if f[j] in ('&','!','^'):
                        edges.append((f[0],f[j+1],f[j]))
                for i,a in enumerate(names):
                    for b in names[:i]:
                        if rng.random()<.06:
                            held.append((a,b))
                        else:
                            links[a].add(b)
                            links[b].add(a)
            for x,y,kind in edges:
                for a in senses[x]:
                    for b in senses.get(y,[]):
                        if kind=='!':
                            negatives.append((a,b))
                        elif a!=b:
                            near[a].add(b)
                            near[b].add(a)
    for row in LINKS:
        for a,b in zip(row,row[1:]):
            links[a].add(b)
            links[b].add(a)
    names=sorted(links.keys()|near.keys())
    ids={word:i for i,word in enumerate(names)}
    held=[(a,b) for a,b in held if a in ids and b in ids and b not in links.get(a,()) and b not in near.get(a,())]
    return names,ids,links,near,held,negatives

# ------------------------=
# FUNC: indirect_links
# DESC: Reproduce sampled two-hop training pairs for fitting and independent overlap audits.
# ------------------=
def indirect_links(names,ids,links,near,hold,opposites):
    bridges=[]
    blocked=set(hold+opposites)
    blocked.update((b,a) for a,b in hold+opposites)
    rng=random.Random(SEED+1)
    for a in names:
        group=links.get(a,set())|near.get(a,set())
        candidates=set()
        for mid in sorted(group):
            neighbors=links.get(mid,set())|near.get(mid,set())
            if len(neighbors)<=24:
                candidates.update(neighbors)
        options=sorted(b for b in candidates-group-{a} if (a,b) not in blocked)
        bridges.extend((ids[a],ids[b]) for b in rng.sample(options,min(8,len(options))))
    return bridges

# ------------------------=
# FUNC: train
# DESC: Fit normalized distributional embeddings by contrastive learning with random and antonym negatives.
# ------------------=
def train(indirect=False):
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    start=time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    names,ids,links,near,hold,opposites=graph()
    vocab=len(names)
    pairs=torch.tensor([(ids[a],ids[b]) for table in [links,links,near] for a in sorted(table) for b in sorted(table[a])])
    bridges=[]
    if indirect:
        bridges=indirect_links(names,ids,links,near,hold,opposites)
        pairs=torch.cat((pairs,torch.tensor(bridges)))
    neg=torch.tensor([(ids[a],ids[b]) for a,b in opposites if a in ids and b in ids and b not in links.get(a,())])
    dev=torch.tensor([(ids[a],ids[b]) for a,b in hold])
    dev=torch.cat([dev,torch.stack((dev[:,0],dev[:,1].roll(1)),1)])
    target=torch.arange(len(dev))<len(hold)
    table=torch.nn.Embedding(vocab,WIDTH,sparse=True)
    opt=torch.optim.SGD(table.parameters(),lr=1.)
    report=dict(device='cpu',build=out.name,wordnet=SHA,seed=SEED,vocab=vocab,dimensions=WIDTH,
                positive=len(pairs),bridges=len(bridges),antonyms=len(neg),dev=len(dev),epochs=12,curve=[])
    best=float('inf')
    for epoch in range(13):
        with torch.no_grad():
            similarity=F.cosine_similarity(table(dev[:,0]),table(dev[:,1]))
            threshold=.32 if indirect else .23
            loss=float(F.binary_cross_entropy_with_logits((similarity-threshold)*12,target.float()))
            point=dict(epoch=epoch,loss=loss,correct=int(((similarity>threshold)==target).sum()))
            report['curve'].append(point)
            if epoch%3==0:
                print(point,flush=True)
            if loss<best:
                best=loss
                report['selected']=epoch
                torch.save(dict(table=table.state_dict(),optimizer=opt.state_dict(),rng=torch.get_rng_state(),vocab=names),out/'meaning.pt')
                encoded=(F.normalize(table.weight)*127).round().to(torch.int8).numpy()
                with (out/'meaning.bin').open('wb') as f:
                    f.write(b'ORBL01\0\0'+struct.pack('<I',vocab))
                    for name,row in zip(names,encoded,strict=True):
                        f.write(name.encode().ljust(24,b'\0')+row.tobytes())
        if epoch==12:
            break
        for batch in pairs[torch.randperm(len(pairs))].split(1024):
            hard=neg[torch.randint(len(neg),(len(batch)//4,))]
            other=torch.stack([batch[:,0],torch.randint(vocab,(len(batch),))],1)
            samples=torch.cat([batch,other,hard])
            score=F.cosine_similarity(table(samples[:,0]),table(samples[:,1]))
            objective=F.binary_cross_entropy_with_logits((score-.28)*12,(torch.arange(len(samples))<len(batch)).float(),reduction='sum')
            if not torch.isfinite(objective):
                raise ValueError('unstable embeddings')
            opt.zero_grad(set_to_none=True)
            objective.backward()
            opt.step()
    report.update(sha256=digest(out/'meaning.bin'),optimizer_sha256=digest(out/'meaning.pt'),seconds=time.monotonic()-start)
    (out/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train('--indirect' in sys.argv)
