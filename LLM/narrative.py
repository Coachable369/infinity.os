"""Sparse directed transition likelihoods for the experimental Ariaes sentence specialist."""
import re
from collections import Counter

import numpy as np

from contextual import words
from verbal import alignment,content

# ------------------------=
# FUNC: stem
# DESC: Conflate common tense and number variants in both training and inference.
# ------------------=
def stem(w):
    if len(w)>4 and w.endswith(('ied','ies')):
        return w[:-3]+'y'
    if len(w)>4 and w.endswith('s') and not w.endswith('ss'):
        w = w[:-1]
    if len(w)>4 and w.endswith('ed'):
        w = w[:-2]
    elif len(w)>5 and w.endswith('ing'):
        w = w[:-3]
    if len(w)>3 and w[-1]==w[-2] and w[-1] in 'bdgmnprt':
        w = w[:-1]
    return w[:-1] if w.endswith('e') and len(w)>3 else w

# ------------------------=
# FUNC: tokens
# DESC: Remove common auxiliaries before counting each distinct stem once per sentence.
# ------------------=
def tokens(sentence):
    return sorted({stem(t) for t in words(sentence) if len(t)>2})

# ------------------------=
# FUNC: transitions
# DESC: Aggregate adjacent sentence transitions without retaining text. Store only repeated edges.
# ------------------=
def transitions(stories,excluded,normalize):
    idx = {}
    counts = Counter()
    used = 0
    for story in stories:
        lines = re.split(r'[.!?]+\s+',story)
        if any(normalize(line) in excluded for line in lines):
            continue
        prev = []
        for line in lines:
            ids = [idx.setdefault(w,len(idx)) for w in tokens(line)]
            counts.update((a<<32)|b for a in prev for b in ids if a!=b)
            prev = ids
        used += 1
    keys = np.array(sorted(counts),dtype='i8')
    hits = np.array([counts[int(k)] for k in keys],dtype='i4')
    left = np.bincount(keys>>32,weights=hits,minlength=len(idx))
    right = np.bincount(keys&0xffffffff,weights=hits,minlength=len(idx))
    keep = hits>=2
    return dict(vocab=np.array(list(idx)),keys=keys[keep],hits=hits[keep],left=left,right=right,used=used)

class Events:
    # ------------------------=
    # FUNC: __init__
    # DESC: Index the compact sparse count table without pickle or executable serialization.
    # ------------------=
    def __init__(self,path):
        with np.load(path,allow_pickle=False) as blob:
            self.index = {w:i for i,w in enumerate(blob['vocab'])}
            self.keys,self.hits,self.left,self.right = [blob[k] for k in ('keys','hits','left','right')]
        self.total = self.left.sum()

    # ------------------------=
    # FUNC: support
    # DESC: Compare directional event associations to independent occurrence, shrinking rare events.
    # ------------------=
    def support(self,a,b):
        x,y = ([self.index[w] for w in seq if w in self.index] for seq in (a,b))
        z = []
        for i in x:
            for j in y:
                if i==j:
                    continue
                key = (i<<32)|j
                k = int(self.keys.searchsorted(key))
                if k<len(self.keys) and self.keys[k]==key:
                    n = self.hits[k]
                    expected = self.left[i]*self.right[j]/self.total
                    z.append(np.log1p(n/(expected+1))*n/(n+2))
        return [max(z,default=0.),sum(z)/max(1,len(a)*len(b))**.5]

    # ------------------------=
    # FUNC: features
    # DESC: Join asymmetric story support with dense semantic similarity and contextual prediction.
    # ------------------=
    def features(self,lex,net,kind,p,a,b):
        context = net.compare(kind,p,a,b)
        base = content(lex,p)
        premise = tokens(p)
        vectors = []
        for text in (a,b):
            option = tokens(text)
            u,v = (option,premise) if kind=='cause' else (premise,option)
            f = self.support(u,v)
            r = self.support(v,u)
            sim = alignment(lex,base,content(lex,text))
            vectors.append([*f,*r,*sim[6:],len(set(u)&set(v))/max(1,len(option))])
        return np.r_[np.subtract(*vectors),context]

# ------------------------=
# FUNC: select
# DESC: Select feature groups and shrinkage on held-out source folds with no intercept or position bias.
# ------------------=
def select(x,y,fold):
    records = []
    for cols in ([0,1],[0,1,2,3],[4,6,7,8],[0,1,2,3,4,6,7,8],list(range(11)),list(range(12))):
        for penalty in (10.,100.,1000.):
            oof = np.zeros(len(x))
            for k in range(5):
                valid = fold==k
                w = solve(x[~valid],y[~valid],cols,penalty)
                oof[valid] = x[valid]@w
            records.append(dict(columns=cols,penalty=penalty,correct=int((oof*y>0).sum()),
                                mse=float(np.mean((oof-y)**2))))
    best = min(records,key=lambda r:r['mse'])
    return dict(cv=records,best=best,weights=solve(x,y,best['columns'],best['penalty']).tolist())

# ------------------------=
# FUNC: solve
# DESC: Fit regularized comparison weights using scaling from the training fold only.
# ------------------=
def solve(x,y,cols,penalty):
    scale = np.sqrt(np.mean(x[:,cols]**2,axis=0)).clip(.001)
    z = x[:,cols]/scale
    w = np.zeros(x.shape[1])
    w[cols] = np.linalg.solve(z.T@z+penalty*np.eye(len(cols)),z.T@y)/scale
    return w
