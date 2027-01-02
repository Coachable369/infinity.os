"""Train first, then evaluate a frozen readout against matched Ariaes and Hermes observations."""
from archive_paths import run_file
import json
import math
import os
import sys
import time
from itertools import combinations
import re
import numpy as np
import depth
import induction
from standard import BIN,ROOT,digest,read,probe,seal,panel
from simverb import LOCK,PARENT,pairs,trial,paths
from verbal import Lexicon,train,terms

PIN = 'd079d31cbd16559eb2fb2414b556ad817e8eef2a0d0a16aff9f01882e66af001'

# ------------------------=
# FUNC: filtered_dev
# DESC: Exclude any supervision pair co-occurring in a historical panel prompt, without using its answer.
# ------------------=
def filtered_dev():
    dev = pairs('500-dev')
    if seal(dev)!=read(LOCK)['dev']:
        raise ValueError('wrong fitting set')
    blocked = set()
    for task in panel()[0]:
        for q in task.prompts:
            tokens = set(re.findall('[a-z]+',q.lower().partition('?')[0]))
            blocked.update(combinations(sorted(tokens),2))
    return [(a,b,y) for a,b,y in dev if tuple(sorted((a,b))) not in blocked]

# ------------------------=
# FUNC: summarize
# DESC: Treat missing responses and ties as misses and report directional paired disagreements.
# ------------------=
def summarize(y,arms):
    result = dict(n=len(y))
    for name,margins in arms.items():
        if not np.isfinite(margins).all() or margins.shape!=y.shape:
            raise ValueError('invalid observations')
        ok = (margins*(2*y-1))>0
        result[name] = dict(correct=int(ok.sum()),answered=int(np.count_nonzero(margins)))
        if name=='parent':
            original = ok
        elif name=='candidate':
            wins = int((ok&~original).sum())
            losses = int((original&~ok).sum())
            n = wins+losses
            p = min(1,2*sum(math.comb(n,k) for k in range(min(wins,losses)+1))/2**n)
            result.update(wins=wins,losses=losses,paired_p=p)
    return result

# ------------------------=
# FUNC: score
# DESC: Keep the original model response when no features resolve and export subset and per-form results.
# ------------------=
def score(lex,rows,parent,hermes,w,control,seen):
    t = time.monotonic()
    parsed = [terms(q) for q,_ in rows]
    x = np.stack([lex.features(a,b) for a,b,_ in parsed])
    signs = np.array([s for _,_,s in parsed])
    y = np.array([v for _,v in rows])
    margins = signs*(w[0]+x@w[1:])
    covered = np.any(x!=0,axis=1)
    arms = dict(parent=np.array(parent),Hermes=np.array(hermes),
                context=signs*(control[0]+x[:,0]*control[1]),candidate=np.where(covered,margins,parent))
    elapsed = time.monotonic()-t
    result = summarize(y,arms)
    result.update(seconds=elapsed,resolved=int(covered.sum()))
    for name,mask in [('no_edge',~np.any(x[:,2:5],axis=1)),
                      ('new_words',np.array([a not in seen and b not in seen for a,b,_ in parsed])),
                      ('similar',signs*(2*y-1)>0),('dissimilar',signs*(2*y-1)<0)]:
        result[name] = summarize(y[mask],{k:v[mask] for k,v in arms.items()})
    result['margins'] = {k:v.tolist() for k,v in arms.items()}
    return result

# ------------------------=
# FUNC: run
# DESC: Commit development-only coefficients to disk before opening benchmark labels or predictions.
# ------------------=
def run(ref):
    if digest(LOCK)!=PIN:
        raise ValueError('unverified split')
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    bank,model = paths(PARENT)
    lex = Lexicon(run_file(model),PARENT['model'])
    dev = filtered_dev()
    seen = {word for a,b,_ in dev for word in (a,b)}
    x = np.stack([lex.features(a,b) for a,b,_ in dev])
    y = np.array([v for _,_,v in dev])
    w,control = train(x,y),train(x[:,:1],y)
    head = dict(model=PARENT['model'],dev=seal(dev),n=len(dev),weights=w.tolist(),control=control.tolist())
    (out/'head.json').write_text(json.dumps(head,indent=2,allow_nan=False)+'\n')
    rows,spec = trial()
    if read(LOCK)!=spec:
        raise ValueError('invalid trial')
    orig = read(run_file(ref, 'json'))
    hermes = read(ref/'hermes.json')
    if orig['sha256']!=spec['prompts'] or hermes['sha256']!=spec['prompts'] or hermes['build']!=ref.name:
        raise ValueError('unmatched inputs')
    report = dict(build=out.name,reference=ref.name,protocol=PIN,head=digest(out/'head.json'))
    report['simverb'] = score(lex,rows,orig['margins'],[a-b for a,b in hermes['logits']],w,control,seen)
    for suite,domain in [(depth,'verbal'),(induction,'semantics')]:
        gold = iter(suite.reference())
        report[domain] = []
        for form in suite.locked_forms():
            batch = [(q,y,m) for (g,q,y,_),m in zip(form,[next(gold) for _ in form],strict=True) if g==domain]
            prompts = [q for q,_,_ in batch]
            old = probe([BIN/'assess',run_file(model),bank/'core.bin',PARENT['bank']],'binary',prompts,1)
            report[domain].append(score(lex,[(q,y) for q,y,_ in batch],old,[m for _,_,m in batch],w,control,seen))
    (out/'study.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print({k:v for k,v in report['simverb'].items() if k!='margins'})
    for group in ('verbal','semantics'):
        print(group,[[row[a]['correct'] for a in ('parent','Hermes','candidate')] for row in report[group]])

if __name__=='__main__':
    run(ROOT/'runs'/sys.argv[1])
