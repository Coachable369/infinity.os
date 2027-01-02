"""Blind paired scoring after the predictor processes have finished. No reader imports."""
from collections import defaultdict
from pathlib import Path
from itertools import product
import json, math, random, statistics, sys
from qa14_base import output, require, read, save, digest

LOCK='848dd1ac4d7447d70dbb7917f23cce3e111eee5b24184dead0830516305d2aae'
PINS={'Hermes':'91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2',
      'Qwen':'74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db'}


# ------------------------=
# FUNC: panel
# DESC: Score two presentations jointly with omissions counted as errors.
# ------------------=
def panel(keys,values,study):
    items=defaultdict(dict)
    hits=[]
    attempted=0
    for (arm,family,i,side),v in zip(keys,values,strict=True):
        require(type(v) in (float,int) and math.isfinite(v))
        if arm!=study:
            continue
        require(side in (0,1) and side not in items[family,i])
        hit=int(v*(1-2*side)>0)
        hits.append(hit)
        attempted+=int(v!=0)
        items[family,i][side]=hit
    require(items and all(set(pair)=={0,1} for pair in items.values()))
    grouped=defaultdict(list)
    paired=[]
    for (family,i),pair in sorted(items.items()):
        paired.append(min(pair.values()))
        grouped[family].append(paired[-1])
    return dict(n=len(paired),both=sum(paired),individual=sum(hits),answered=attempted,
                families={f:statistics.mean(v) for f,v in grouped.items()},pairs=paired,hits=hits)


# ------------------------=
# FUNC: paired
# DESC: Use exact directional family sign flips and paired cluster bootstrap intervals.
# ------------------=
def paired(a,b):
    d=[a['families'][f]-b['families'][f] for f in sorted(a['families'])]
    require(0<len(d)<=16 and a['families'].keys()==b['families'].keys())
    rng=random.Random(370108)
    samples=sorted(100*sum(rng.choices(d,k=len(d)))/len(d) for _ in range(10000))
    p=sum(math.fsum(x*s for x,s in zip(d,signs))>=math.fsum(d)-1e-10
          for signs in product((-1,1),repeat=len(d)))/(2**len(d))
    transitions=list(zip(a['pairs'],b['pairs'],strict=True))
    wins,losses=transitions.count((1,0)),transitions.count((0,1))
    n=wins+losses
    tail=min(1.,2*sum(math.comb(n,k) for k in range(min(wins,losses)+1))/2**n)
    raw=list(zip(a['hits'],b['hits'],strict=True))
    return dict(pp=100*statistics.mean(d),ci=[samples[249],samples[9749]],p=p,
                wins=wins,losses=losses,raw_wins=raw.count((1,0)),raw_losses=raw.count((0,1)),item_p=tail)


# ------------------------=
# FUNC: holm
# DESC: Keep the missing independent composite in the correction family.
# ------------------=
def holm(tests):
    adjusted={}
    last=0.
    for i,(key,p) in enumerate(sorted(tests.items(),key=lambda t:t[1])):
        last=max(last,min(1.,p*(len(tests)-i)))
        adjusted[key]=last
    return adjusted


# ------------------------=
# FUNC: score
# DESC: Validate assignments, weight provenance and score all rows including disagreements.
# ------------------=
def score(src,trial,out):
    require(digest(src/'lock.json')==LOCK)
    lock=read(src/'lock.json')
    require(all(digest(src/(key+'.json'))==lock[key] for key in ('inputs','keys')))
    require(read(trial/'identity.json')['lock']==LOCK)
    require(read(trial/'before.json')==read(trial/'after.json')==lock['guard'])
    runs={k:read(trial/(k+'.json')) for k in ('anchor','parent','candidate')}
    for key,sha in PINS.items():
        run=read(src/(key+'.json'))
        require(run['inputs']==lock['inputs'] and run['model']==key and run['resources']['sha256']==sha)
        runs[key]=run
    keys=read(src/'keys.json')
    report={}
    for name,n in [('new',12),('replication',4)]:
        results={k:panel(keys,run['predictions'],name) for k,run in runs.items()}
        require(all(r['n']==20*n and len(r['families'])==n for r in results.values()))
        tests={k:paired(results['candidate'],r) for k,r in results.items() if k!='candidate'}
        report[name]=dict(results=results,tests=tests)
        print(name,{k:[r['both'],r['individual'],r['answered']] for k,r in results.items()},tests['Hermes'],tests['parent'])
    adj=holm(dict(composite=1.,**{k:v['tests']['Hermes']['p'] for k,v in report.items()}))
    print('adjusted',adj)
    save(out,'comparison',dict(studies=report,adjusted=adj,composite_available=False,
        resources={k:r.get('resources',r.get('usage')) for k,r in runs.items()},
        source=src.name,trial=trial.name))


if __name__=='__main__':
    score(Path(sys.argv[1]),Path(sys.argv[2]),output())
