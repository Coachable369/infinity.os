"""Train Ariaes from random initialization on CPU. No network, accelerator or base model."""
import argparse
import hashlib
import json
import math
import os
import random
import resource
import struct
import sys
import time
from collections import defaultdict
from pathlib import Path

import numpy as np
import torch
import torch.nn as nn
import torch.nn.functional as F
from corpus import ROOT, SIDE, COLORS, SHAPES, examples, words, masks

WIDTH, HEADS, DEPTH, LIMIT = 128, 4, 3, 112
PAD, UNKNOWN, START, ANSWER, END, DRAW = range(6)
SPECIAL = ['<pad>', '<unknown>', '<start>', '<answer>', '<end>', '<draw>']

# ------------------------=
# FUNC: dataset
# DESC: Fit a shared vocabulary on the training split only. Keep image targets out of text sequences.
# ------------------=
def dataset():
    rows = list(examples())
    pieces = set()
    seen = set()
    for split, group, prompt, answer in rows:
        if split == 'train':
            seen.add((group == 'image', tuple(words(prompt, True))))
            pieces.update(words(prompt, True))
            if group != 'image':
                pieces.update(words(answer))
    vocab = SPECIAL + sorted(pieces)
    ids = {w:i for i,w in enumerate(vocab)}
    data = defaultdict(list)
    for split, group, prompt, answer in rows:
        tokens = words(prompt, True)
        if split == 'val' and (group == 'image',tuple(tokens)) in seen:
            raise ValueError('Prompt leakage: '+prompt)
        x = [DRAW if group=='image' else START]+[ids.get(w,UNKNOWN) for w in tokens]+[ANSWER]
        y = list(answer) if group=='image' else [ids[w] for w in words(answer)]+[END]
        if len(x)+len(y)>LIMIT:
            raise ValueError((prompt,len(x)+len(y)))
        data[split,group].append((x,y,prompt))
    return vocab,data

class Block(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Pre-normalized causal multi-head attention and a two-times-width feed-forward layer.
    # ------------------=
    def __init__(self):
        super().__init__()
        self.qkv = nn.Linear(WIDTH,3*WIDTH,bias=False)
        self.out = nn.Linear(WIDTH,WIDTH,bias=False)
        self.up = nn.Linear(WIDTH,2*WIDTH,bias=False)
        self.down = nn.Linear(2*WIDTH,WIDTH,bias=False)

    # ------------------------=
    # FUNC: forward
    # DESC: Attend to the prefix and apply a rectified residual update.
    # ------------------=
    def forward(self, x):
        batch, length, width = x.shape
        q,k,v = self.qkv(F.rms_norm(x,(width,),eps=1e-5)).reshape(
            batch,length,3,HEADS,width//HEADS).permute(2,0,3,1,4).unbind(0)
        attended = F.scaled_dot_product_attention(q,k,v,is_causal=True)
        x = x + self.out(attended.transpose(1,2).reshape(batch,length,width))
        return x + self.down(F.relu(self.up(F.rms_norm(x,(width,),eps=1e-5))))

class Ariaes(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Allocate independent randomly initialized language and pixel predictors.
    # ------------------=
    def __init__(self, count):
        super().__init__()
        self.token = nn.Embedding(count,WIDTH)
        self.position = nn.Embedding(LIMIT,WIDTH)
        self.layers = nn.Sequential(*(Block() for _ in range(DEPTH)))
        self.output = nn.Linear(WIDTH,count,bias=False)
        self.pixels = nn.Linear(WIDTH,SIDE*SIDE+3,bias=False)
        for p in self.parameters():
            nn.init.normal_(p,std=.04)

    # ------------------------=
    # FUNC: forward
    # DESC: Project normalized hidden states onto the text vocabulary or a dense silhouette and RGB head.
    # ------------------=
    def forward(self,x,positions=None):
        h = self.layers(self.token(x)+self.position.weight[:x.shape[1]])
        if positions is not None:
            h = h[torch.arange(len(x)),positions]
            return self.pixels(F.rms_norm(h,(WIDTH,),eps=1e-5))
        return self.output(F.rms_norm(h,(WIDTH,),eps=1e-5))

# ------------------------=
# FUNC: batch
# DESC: Pad only to the current batch maximum. Mask prompts and padding in the language objective.
# ------------------=
def batch(rows, image):
    length = max(len(x) if image else len(x)+len(y)-1 for x,y,_ in rows)
    source = np.zeros((len(rows),length),dtype=np.int64)
    target = np.zeros_like(source)
    for i,(x,y,_) in enumerate(rows):
        source[i,:len(x)] = x
        if not image:
            source[i,len(x):len(x)+len(y)-1] = y[:-1]
            target[i,len(x)-1:len(x)+len(y)-1] = y
    if image:
        return torch.from_numpy(source),torch.tensor([len(x)-1 for x,_,_ in rows]),torch.tensor([y for _,y,_ in rows])
    return torch.from_numpy(source),torch.from_numpy(target)

MASKS = torch.from_numpy(masks())
RGB = torch.tensor(list(COLORS.values()),dtype=torch.float32)/255

# ------------------------=
# FUNC: objective
# DESC: Measure masked next-token loss or joint per-pixel and color reconstruction loss.
# ------------------=
def objective(net, rows, image):
    if image:
        x,pos,y = batch(rows,True)
        pred = net(x,pos)
        loss = F.binary_cross_entropy_with_logits(pred[:,:-3],MASKS[y[:,0]])
        return loss + 8*F.mse_loss(pred[:,-3:].sigmoid(),RGB[y[:,1]])
    x,y = batch(rows,False)
    return F.cross_entropy(net(x).flatten(0,1),y.flatten(),ignore_index=PAD)

# ------------------------=
# FUNC: evaluate
# DESC: Record separate held-out losses and image accuracy without using validation examples for updates.
# ------------------=
@torch.no_grad()
def evaluate(net, data):
    scores = {}
    for (split,group),rows in data.items():
        if split != 'val':
            continue
        if group=='image':
            x,pos,y = batch(rows,True)
            pred = net(x,pos)
            fg = pred[:,:-3]>0
            shape = MASKS[y[:,0]]>.5
            scores['image_iou'] = round(((fg&shape).sum(1)/(fg|shape).sum(1)).mean().item(),5)
            scores['rgb_mae'] = round((pred[:,-3:].sigmoid()-RGB[y[:,1]]).abs().mean().item(),5)
        else:
            losses = []
            for i in range(0,len(rows),32):
                x,y = batch(rows[i:i+32],False)
                logits = net(x)
                losses.extend(F.cross_entropy(logits[y!=0],y[y!=0],reduction='none').tolist())
            scores[group+'_nll'] = round(float(np.mean(losses)),5)
    return scores

# ------------------------=
# FUNC: export
# DESC: Pack all matrices in forward order with per-row symmetric signed 8-bit weights and float32 scales.
# ------------------=
def export(net, vocab):
    buf = bytearray(struct.pack('<8s6I',b'ORBIT01\0',len(vocab),WIDTH,HEADS,DEPTH,LIMIT,SIDE))
    for w in vocab:
        buf.extend(bytes([len(w)])+w.encode('ascii'))
    for p in net.parameters():
        w = p.detach().numpy()
        s = np.maximum(abs(w).max(axis=1)/127,1e-9)
        buf.extend(s.astype('<f4').tobytes())
        buf.extend(np.rint(w/s[:,None]).clip(-127,127).astype('int8').tobytes())
    return buf

# ------------------------=
# FUNC: main
# DESC: Train from scratch with bounded CPU workers, save training evidence and stage a candidate for native testing.
# ------------------=
def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--steps',type=int,default=3600)
    parser.add_argument('--seed',type=int,default=3729)
    parser.add_argument('--threads',type=int,default=4)
    args = parser.parse_args()
    if args.steps<10 or args.threads<1:
        parser.error('At least ten steps and one CPU thread are required.')
    torch.set_num_threads(args.threads)
    torch.set_num_interop_threads(1)
    torch.set_default_device('cpu')
    torch.manual_seed(args.seed)
    rng = random.Random(args.seed)
    vocab,data = dataset()
    net = Ariaes(len(vocab))
    assert all(p.device.type=='cpu' for p in net.parameters())
    optimizer = torch.optim.AdamW(net.parameters(),lr=.002,betas=(.9,.96),weight_decay=.03)
    run = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    run.mkdir(parents=True)
    report = dict(build=run.name,device='cpu',seed=args.seed,threads=args.threads,steps=args.steps,
        torch=torch.__version__,numpy=np.__version__,parameters=sum(p.numel() for p in net.parameters()),
        vocab=len(vocab),counts={'/'.join(k):len(v) for k,v in data.items()},
        inputs={s:hashlib.sha256((ROOT/s).read_bytes()).hexdigest() for s in ['corpus.py','data/guide.tsv','train.py']},
        initial=evaluate(net,data))
    print(json.dumps(report),flush=True)
    buckets = defaultdict(list)
    for (split,group),rows in data.items():
        if split == 'train':
            for row in rows:
                buckets[group,(len(row[0])+len(row[1]))//16].append(row)
    groups = ['os','chat','code','math','image']
    choices = {g:[v for (name,_),v in buckets.items() if name==g] for g in groups}
    start = time.monotonic()
    tokens = 0
    for step in range(1,args.steps+1):
        group = rng.choices(groups,weights=[29,18,25,12,16])[0]
        pool = choices[group]
        bucket = rng.choices(pool,weights=[len(v) for v in pool])[0]
        rows = rng.choices(bucket,k=32 if group!='image' else 48)
        tokens += sum(len(x)+(0 if group=='image' else len(y)) for x,y,_ in rows)
        lr = .0015*min(step/80,1)*(.12+.88*(1+math.cos(math.pi*step/args.steps))/2)
        optimizer.param_groups[0]['lr'] = lr
        optimizer.zero_grad(set_to_none=True)
        loss = objective(net,rows,group=='image')
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(),1.0,error_if_nonfinite=True)
        optimizer.step()
        if step%400==0 or step==args.steps or step==50:
            print(step,round(time.monotonic()-start,1),evaluate(net,data),flush=True)
    buf = export(net,vocab)
    report.update(final=evaluate(net,data),seconds=round(time.monotonic()-start,2),tokens=tokens,
        peak_rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024),
        sha256=hashlib.sha256(buf).hexdigest(),bytes=len(buf))
    (run/'ariaes.bin').write_bytes(buf)
    (run/'training.json').write_text(json.dumps(report,indent=2)+'\n')
    torch.save(net.state_dict(),run/'float32.pt')
    print(run,report,flush=True)

if __name__=='__main__':
    main()
