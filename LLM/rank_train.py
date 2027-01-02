"""CPU-only low-rank adaptation of Ariaes for evidence selection. Uses train and validation only."""
import hashlib
import json
import os
import random
import time
import resource
import sys
import struct
from pathlib import Path
import torch
from torch import nn
from torch.nn import functional as F
from core_train import backbone,digest
from train import export
from retrieval import Index,ROOT,prompt,tokens,TEMPLATES
from wikiqa import load,HASHES

PARENT = ROOT/'artifacts/recall/ariaes.bin'
TEACH = ROOT/'bench/results/grounding/train.json'
SEED = 66781

# ------------------------=
# FUNC: vocabulary
# DESC: Preserve every existing token ID in the frozen Ariaes checkpoint.
# ------------------=
def vocabulary():
    data = PARENT.read_bytes()
    n = struct.unpack_from('<I',data,8)[0]
    at = 32
    vocab = []
    for _ in range(n):
        size = data[at]
        vocab.append(data[at+1:at+1+size].decode('ascii'))
        at += size+1
    return vocab

class Delta(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Initialize a rank-eight update at exactly zero over a frozen projection.
    # ------------------=
    def __init__(self,linear):
        super().__init__()
        self.base = linear
        self.a = nn.Parameter(torch.randn(8,linear.in_features)*.03)
        self.b = nn.Parameter(torch.zeros(linear.out_features,8))
    # ------------------------=
    # FUNC: forward
    # DESC: Adapt attention without allocating a second trainable dense matrix.
    # ------------------=
    def forward(self,x):
        return self.base(x)+F.linear(F.linear(x,self.a),self.b)

# ------------------------=
# FUNC: examples
# DESC: Derive candidate inputs from unlabeled sentences and separately retain human supervision.
# ------------------=
def examples(rows,ids,template):
    idx = Index([a for _,a,_ in rows])
    q = rows[0][0]
    features = idx.search(q)
    inputs = [prompt(tokens(q),r,s,ids,template) for r,s in zip(idx.rows,features,strict=True)]
    return [[2]+[ids[t] for t in p.split()]+[3] for p in inputs],features

# ------------------------=
# FUNC: margins
# DESC: Evaluate only the two necessary vocabulary projections at the final prompt position.
# ------------------=
def margins(net,inputs,labels):
    x = nn.utils.rnn.pad_sequence([torch.tensor(r) for r in inputs],batch_first=True)
    h = net.layers(net.token(x)+net.position.weight[:x.shape[1]])
    h = h[torch.arange(len(x)),torch.tensor(list(map(len,inputs)))-1]
    return F.rms_norm(h,(128,),eps=1e-5) @ (net.output.weight[labels[0]]-net.output.weight[labels[1]])

# ------------------------=
# FUNC: predict
# DESC: Evaluate a prompt policy in fixed-size CPU batches without persisting hidden states.
# ------------------=
@torch.no_grad()
def predict(net,x,labels):
    return torch.cat([margins(net,x[i:i+48],labels) for i in range(0,len(x),48)])

# ------------------------=
# FUNC: metrics
# DESC: Rank within article, breaking exact ties in original order and scoring all answerable questions.
# ------------------=
def metrics(groups,scores):
    correct,rr,n = 0,0.,0
    for key,rows in groups.items():
        if not any(y for _,_,y in rows):
            continue
        order = sorted(range(len(rows)),key=lambda i:-scores[key][i])
        rank = next(j for j,i in enumerate(order,1) if rows[i][2])
        correct += rank==1
        rr += 1/rank
        n += 1
    return dict(n=n,correct=correct,mrr=round(rr/n,6))

# ------------------------=
# FUNC: flatten
# DESC: Build contiguous query groups, retaining boundaries independently of training targets.
# ------------------=
def flatten(groups,ids,template):
    inputs,features,slices = [],[],{}
    for key,rows in groups.items():
        seq,f = examples(rows,ids,template)
        slices[key] = slice(len(inputs),len(inputs)+len(seq))
        inputs.extend(seq)
        features.extend(f)
    return inputs,features,slices

# ------------------------=
# FUNC: grouped
# DESC: Reconstruct query groups from a complete score vector.
# ------------------=
def grouped(scores,slices):
    return {k:scores[s] for k,s in slices.items()}

# ------------------------=
# FUNC: run
# DESC: Select a prompt using development questions, then fit ablations from identical initial weights.
# ------------------=
def run():
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    start = time.monotonic()
    vocab = vocabulary()
    ids = {v:i for i,v in enumerate(vocab)}
    labels = [ids['A'],ids['B']]
    net = backbone(vocab,PARENT)
    train = load('train')
    dev = load('validation')
    teacher = json.loads(TEACH.read_bytes())
    if teacher['split']!='train' or teacher['hash']!=HASHES['train'] or not teacher['scores'].keys()<=train.keys():
        raise ValueError('unverified teacher')
    dev = {k:r for k,r in dev.items() if any(y for _,_,y in r)}
    choices = []
    for template in range(len(TEMPLATES)):
        inputs,_,splits = flatten(dev,ids,template)
        values = predict(net,inputs,labels).tolist()
        choices.append(metrics(dev,grouped(values,splits)))
    fmt = max(range(len(choices)),key=lambda i:(choices[i]['correct'],choices[i]['mrr']))
    print(folder,choices,fmt,flush=True)
    dx,_,ds = flatten(dev,ids,fmt)
    train = {k:r for k,r in train.items() if any(y for _,_,y in r) and any(not y for _,_,y in r)}
    inputs,features,slices = flatten(train,ids,fmt)
    y = torch.tensor([y for rows in train.values() for _,_,y in rows],dtype=torch.float)
    reference = predict(net,inputs,labels)
    soft = torch.full_like(y,-1.)
    for key,values in teacher['scores'].items():
        soft[slices[key]] = (torch.tensor(values)/2).sigmoid()
    pairs = []
    rng = random.Random(SEED)
    for s in slices.values():
        items = range(s.start,s.stop)
        negatives = [i for i in items if not y[i]]
        hard = max(negatives,key=lambda i:features[i][0]+features[i][1])
        for i in items:
            if y[i]:
                pairs.extend([(i,hard),(i,rng.choice(negatives))])
    print('preferences',len(pairs),'teacher',int((soft>=0).sum()),flush=True)
    result = dict(build=folder.name,seed=SEED,base=digest(PARENT),teacher=digest(TEACH),device='cpu',
                  prompts=choices,template=fmt,train_questions=len(train),preference_pairs=len(pairs),
                  teacher_items=int((soft>=0).sum()),variants={})
    for variant in ('supervised','preference','distilled'):
        model = backbone(vocab,PARENT)
        torch.manual_seed(SEED)
        for block in model.layers:
            block.qkv = Delta(block.qkv)
            block.out = Delta(block.out)
        params = [p for p in model.parameters() if p.requires_grad]
        result['trainable'] = sum(p.numel() for p in params)
        opt = torch.optim.AdamW(params,lr=.003,weight_decay=.02)
        for epoch in range(2):
            for batch in torch.randperm(len(pairs)).split(24):
                idx = torch.tensor([pairs[i] for i in batch]).flatten()
                pred = margins(model,[inputs[i] for i in idx],labels)
                loss = F.binary_cross_entropy_with_logits(pred,y[idx])
                if variant!='supervised':
                    ratios = (pred-reference[idx]).reshape(-1,2)
                    loss = loss+.4*F.softplus(-.3*(ratios[:,0]-ratios[:,1])).mean()
                if variant=='distilled':
                    valid = soft[idx]>=0
                    if valid.any():
                        loss = loss+.35*F.binary_cross_entropy_with_logits(pred[valid]/2,soft[idx][valid])
                opt.zero_grad(set_to_none=True)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(params,1.,error_if_nonfinite=True)
                opt.step()
        # Fuse the deltas into their projections, then evaluate the actual re-quantized model.
        with torch.no_grad():
            for block in model.layers:
                for key in ('qkv','out'):
                    delta = getattr(block,key)
                    delta.base.weight.add_(delta.b@delta.a)
                    setattr(block,key,delta.base)
        out = folder/variant
        out.mkdir()
        path = out/'ariaes.bin'
        path.write_bytes(export(model,vocab))
        (out/'training.json').write_text(json.dumps(dict(sha256=digest(path)))+'\n')
        values = predict(backbone(vocab,path),dx,labels).tolist()
        score = metrics(dev,grouped(values,ds))
        result['variants'][variant] = dict(sha256=digest(path),**score)
        print(variant,score,round(time.monotonic()-start,2),flush=True)
    result.update(seconds=round(time.monotonic()-start,3),rss=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    (folder/'training.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    run()
