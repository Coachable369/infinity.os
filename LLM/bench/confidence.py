"""Fit a separate support predictor. Reserve the official validation split for setting a single cutoff."""
import sys
import os
from pathlib import Path
import json
import math
import numpy as np
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from grounded import Library,MODEL,SELECTION,ROOT,Worker
from wikiqa import load
from retrieval import terms,tokens

# ------------------------=
# FUNC: examples
# DESC: Split on whole normalized queries and derive confidence from the selected line before reading labels.
# ------------------=
def examples(split,folder,worker,seen):
    path = folder/'input.txt'
    output = {}
    groups = load(split)
    try:
        for key,rows in groups.items():
            q = rows[0][0]
            signature = tuple(tokens(q))
            if signature in seen:
                continue
            path.write_text('\n'.join(r[1] for r in rows))
            try:
                lib = Library(path)
            except ValueError:
                continue
            result = lib.lookup(q,worker,False)
            if result is None:
                continue
            i = result['line']-1
            idx = lib.index
            f = idx.search(q)
            bm,semantic,cov,bigram = f[i]
            other = max((r[0] for j,r in enumerate(f) if j!=i),default=0.)
            words = idx.rows[i]
            keys = set(terms(signature))
            extras = set(terms(words))-keys
            numeric = any(w.isdigit() for w in extras)
            indicators = [w in signature for w in ('where','which','when','what','how','who','why','many')]
            x = [bm,semantic,cov,bigram,bm-other,bm/(other+.1),len(keys),len(words),len(extras),i==0,
                 i/len(rows),len(rows),numeric,numeric and ('when' in signature or 'many' in signature),
                 any(w in words for w in ('was','is','are','were')),lib.short,*indicators]
            output[key] = (x,rows[i][2],any(r[2] for r in rows))
    finally:
        path.unlink(missing_ok=True)
    seen.update(tuple(tokens(g[0][0])) for g in groups.values())
    x,y,supported = zip(*output.values())
    return list(output),np.array(x,dtype=float),np.array(y),np.array(supported)

# ------------------------=
# FUNC: measure
# DESC: Retain count, false matches and the Wilson 95 percent lower bound to expose small-sample risk.
# ------------------=
def measure(p,y,supported,t):
    mask = p>=t
    n = int(mask.sum())
    good = int(y[mask].sum())
    r = good/max(n,1)
    z = 1.96
    low = (good+.5*z*z-z*math.sqrt(good*(1-r)+.25*z*z))/(n+z*z)
    return dict(selected=n,correct=good,precision=r,lower=low,unsupported=int((~supported & mask).sum()))

# ------------------------=
# FUNC: run
# DESC: Freeze a regularized logistic verifier and its threshold before reading test outcomes.
# ------------------=
def run():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    seen = set()
    worker = Worker(MODEL/'ariaes.bin',SELECTION['sha256'])
    try:
        _,x,y,_ = examples('train',folder,worker,seen)
        mu,scale = x.mean(axis=0),np.maximum(.1,x.std(axis=0))
        # ------------------------=
        # FUNC: prepare
        # DESC: Standardize using only training rows, clip outliers and append an intercept.
        # ------------------=
        def prepare(a):
            return np.column_stack((np.clip((a-mu)/scale,-5,5),np.ones(len(a))))
        x = prepare(x)
        beta = np.zeros(x.shape[1])
        # ------------------------=
        # FUNC: predict
        # DESC: Compute bounded class probabilities using the fitted coefficients.
        # ------------------=
        def predict(a):
            return 1/(1+np.exp(-np.clip(a@beta,-40,40)))
        penalty = np.diag([4.]*(len(beta)-1)+[0.])
        for _ in range(18):
            p = predict(x)
            beta -= np.linalg.solve(x.T@((p*(1-p))[:,None]*x)+penalty,x.T@(p-y)+penalty@beta)
        _,a,b,c = examples('validation',folder,worker,seen)
        p = predict(prepare(a))
        trials = [(t,measure(p,b,c,t)) for t in np.arange(1,20)/20]
        # Require 80% precision on >=20 quotations for answer promotion. Otherwise test exploratory 0.5 only.
        t,dev = next(((t,r) for t,r in trials if r['selected']>=20 and r['precision']>=.8),trials[9])
        lock = dict(build=folder.name,train=len(x),validation=len(a),beta=beta.tolist(),mean=mu.tolist(),
                    scale=scale.tolist(),threshold=t,dev=dev,trials=trials)
        (folder/'lock.json').write_text(json.dumps(lock)+'\n')
        ids,a,b,c = examples('test',folder,worker,seen)
        p = predict(prepare(a))
        test = measure(p,b,c,t)
        allow = all(r['selected']>=20 and r['precision']>=.8 for r in (dev,test))
        lock.update(test=test,baseline=measure(p,b,c,0.),allow=allow,probabilities=dict(zip(ids,p.tolist())))
        (folder/'confidence.json').write_text(json.dumps(lock,allow_nan=False)+'\n')
        print(folder,dev,test,allow)
    finally:
        worker.close()

if __name__=='__main__':
    run()
