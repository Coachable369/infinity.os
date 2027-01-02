"""CPU word alignment and directed relation learning over Ariaes's resident lexical tables."""
import re
from functools import lru_cache

import numpy as np
import torch
from torch import nn
from torch.nn import functional as F

from verbal import STOP

NEG = frozenset("not no never neither without nobody nothing none nowhere cannot".split())
FUNCTION = (STOP | frozenset("are am being who what will would can could does there some any has also been".split())) - NEG
ENTAIL = re.compile(r"Premise: (.+?) Hypothesis: (.+) Does the premise entail the hypothesis\? A\) (Yes B\) No|No B\) Yes)\. Answer A or B\.")
CHOICE = re.compile(r"(.+) Which is the more likely (cause|effect|solution)\? A\) (.+) B\) (.+) Answer A or B\.")

# ------------------------=
# FUNC: parse
# DESC: Derive the direction and alternatives from input text alone, preserving negation and option order.
# ------------------=
def parse(text):
    match = CHOICE.fullmatch(text)
    if match:
        p, kind, a, b = match.groups()
        return kind,p,a,b,1
    match = ENTAIL.fullmatch(text)
    if match:
        p,h,order = match.groups()
        return 'entails',p,h,'',1 if order.startswith('Yes') else -1
    raise ValueError('unsupported comparison')

# ------------------------=
# FUNC: words
# DESC: Keep numbers, directions, negation and predicates. Suppress grammatical fillers.
# ------------------=
def words(text):
    tokens = re.findall(r"[a-z]+|[0-9]+", text.lower().replace("n’t"," not").replace("n't"," not"))
    return [t for t in tokens if t not in FUNCTION] or tokens

class Encoder:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the immutable quantized vocabulary and give unseen symbols distinct equality tests.
    # ------------------=
    def __init__(self,lex):
        self.index = {bytes(w).decode():i+1 for i,w in enumerate(lex.words)}
        self.vectors = np.zeros((len(lex.words)+1,200),dtype=np.float32)
        self.vectors[1:] = lex.vectors[:,96:]
        self.vectors /= np.maximum(1,np.linalg.norm(self.vectors,axis=1,keepdims=True))

    # ------------------------=
    # FUNC: lookup
    # DESC: Use conservative inflection fallback when a surface form has no resident vector.
    # ------------------=
    @lru_cache(maxsize=60000)
    def lookup(self,t):
        if t in self.index:
            return self.index[t]
        for suffix in ('ing','ed','es','s'):
            if t.endswith(suffix):
                for s in (t[:-len(suffix)], t[:-len(suffix)]+'e'):
                    if s in self.index:
                        return self.index[s]
        return 0

    # ------------------------=
    # FUNC: pair
    # DESC: Pool local semantic alignments, mismatch vectors, relative order, quantities and polarity.
    # ------------------=
    def pair(self,p,h):
        a,b = words(p)[:128],words(h)[:128]
        if not a or not b:
            raise ValueError('empty content')
        x,y = (self.vectors[[self.lookup(w) for w in seq]] for seq in (a,b))
        align = x @ y.T
        hits = [(i,j) for i,u in enumerate(a) for j,v in enumerate(b) if u==v]
        for i,j in hits:
            align[i,j] = 1.
        top = align.max(1),align.max(0)
        shared = set(a)&set(b)
        extras = [len(shared)/len(set(b)),len(shared)/len(set(a)),
                  sum(a[i:i+2]==b[j:j+2] for i,j in hits if i+1<len(a))/len(b),
                  sum(i>k and j<l for i,j in hits for k,l in hits)/max(1,len(hits)**2)]
        pooled = []
        for seq,z,m in zip((a,b),(x,y),top):
            extras.extend((len(seq)**-.5, bool(NEG.intersection(seq)),
                           any(t.isdigit() and t not in shared for t in seq),
                           m.min(),m.mean(),m.max(),(m>.45).mean(),(m>.95).mean()))
            weight = (1-m).clip(0,1)
            pooled.append((z.sum(0)/len(seq)**.5,weight@z/max(1,np.linalg.norm(weight))))
        (u,r),(v,s) = pooled
        extras.extend((u@v,r@s))
        return np.concatenate((extras, u,v,r,s,u*v,r*s)).astype('f')

# ------------------------=
# FUNC: classifier
# DESC: Score each proposed outcome separately with the same parameters, forcing order equivariance.
# ------------------=
def classifier(width):
    return nn.Sequential(nn.Linear(width,96), nn.GELU(), nn.Dropout(.35),
                         nn.Linear(96,32), nn.GELU(), nn.Linear(32,1)).cpu()

# ------------------------=
# FUNC: encode
# DESC: Align premise to hypothesis for inference and present cause before consequence for both directions.
# ------------------=
def encode(enc,kind,p,a,b):
    if kind=='entails':
        return np.stack([enc.pair(p,a)])
    if kind not in ('cause','effect','solution'):
        raise ValueError('invalid relation')
    return np.stack([enc.pair(choice,p) if kind=='cause' else enc.pair(p,choice) for choice in (a,b)])

# ------------------------=
# FUNC: margins
# DESC: Share normalization and the neural readout across alternatives. Equal evidence abstains.
# ------------------=
def margins(net,x):
    scores = net(x).squeeze(-1)
    return scores[:,0] if x.shape[1]==1 else scores[:,0]-scores[:,1]

# ------------------------=
# FUNC: fit
# DESC: Keep training statistics and early stopping strictly inside the training partition.
# ------------------=
def fit(arr,y,dev):
    x = torch.from_numpy(arr)
    labels = torch.tensor(y,dtype=torch.float32)
    valid = torch.tensor(dev,dtype=torch.bool)
    ids = torch.where(~valid)[0]
    center = x[ids].mean((0,1))
    scale = x[ids].std((0,1)).clamp_min(.015)
    x = ((x-center)/scale).clamp(-5,5)
    net = classifier(x.shape[-1])
    opt = torch.optim.AdamW(net.parameters(),lr=.002)
    best = float('inf')
    weights = None
    history = []
    for epoch in range(12):
        net.train()
        for batch in ids[torch.randperm(len(ids))].split(256):
            loss = F.binary_cross_entropy_with_logits(margins(net,x[batch]),labels[batch])
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(),2.,error_if_nonfinite=True)
            opt.step()
        net.eval()
        with torch.no_grad():
            pred = margins(net,x[valid])
            loss = F.binary_cross_entropy_with_logits(pred,labels[valid]).item()
            hits = int((pred*(2*labels[valid]-1)>0).sum())
            history.append([epoch+1,loss,hits])
            if loss < best:
                best = loss
                weights = dict(state={k:v.clone() for k,v in net.state_dict().items()},
                               center=center,scale=scale,epoch=epoch+1)
            if epoch+1-weights['epoch'] >= 3:
                break
    return weights,history

class Specialist:
    # ------------------------=
    # FUNC: __init__
    # DESC: Load only tensor checkpoints on CPU, tied to the parent vocabulary.
    # ------------------=
    def __init__(self,lex,path,model):
        blob = torch.load(path,map_location='cpu',weights_only=True)
        if blob['parent']!=model or blob['format']!=1:
            raise ValueError('unpaired specialist')
        self.enc = Encoder(lex)
        self.heads = {}
        for kind in ('entails','event'):
            pack = blob[kind]
            net = classifier(len(pack['center']))
            net.load_state_dict(pack['state'])
            self.heads[kind] = net.eval(),pack['center'],pack['scale']

    # ------------------------=
    # FUNC: compare
    # DESC: Return a signed choice margin for a structured query using only the requested relation.
    # ------------------=
    @torch.inference_mode()
    def compare(self,kind,p,a,b=''):
        net,center,scale = self.heads['entails' if kind=='entails' else 'event']
        x = torch.from_numpy(encode(self.enc,kind,p,a,b))
        result = float(margins(net,((x-center)/scale).clamp(-5,5)[None]))
        if not np.isfinite(result):
            raise ValueError('nonfinite prediction')
        return result
