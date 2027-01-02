"""Measure each activation mechanism with paired, fixed-compute controls on the same alternatives."""
from archive_paths import run_file
import hashlib
import json
import os

import numpy as np

from standard import ROOT,digest,read,seal
from simverb import PARENT,paths
from language12 import trials,table,normalized,protocol
from fit_language12 import examples
from transfer12 import causal
from cross_domain import physical
from score_language12 import REFERENCE,load
from replicate12 import sample,lock,STORY,FIT
from human_hermes import fingerprint
from contextual import parse
from verbal import Lexicon
from narrative import Events,solve
from activation import Graph,evidence
from verbal_study import summarize

REPLICA = '20261231T090932251609Z-15356'

# ------------------------=
# FUNC: features
# DESC: Produce directed features and remove the label before calling either specialist.
# ------------------=
def features(lex,net,events,graphs,qs):
    result = []
    for q in qs:
        kind,p,a,b,_ = parse(q)
        args = kind,p,a,b
        result.append(np.concatenate([events.features(lex,net,*args)]+[g.contrast(*args) for g in graphs]))
    return np.stack(result)

# ------------------------=
# FUNC: learn
# DESC: Fit each ablation with identical regularization and training folds, without touching test labels.
# ------------------=
def learn(x,y,fold):
    base = list(range(12))
    arms = dict(dense=list(range(4,12)),direct=base,one_hop=base+[12,13],
                no_inhibition=base+list(range(20,24)),no_reinforcement=base+list(range(16,20)),
                candidate=base+list(range(12,16)))
    fits = {}
    for name,cols in arms.items():
        pred = np.zeros(len(x))
        for k in range(5):
            v = fold==k
            pred[v] = x[v]@solve(x[~v],y[~v],cols,100.)
        fits[name] = dict(cv=int((y*pred>0).sum()),mse=float(np.mean((y-pred)**2)),
                          weights=solve(x,y,cols,100.).tolist())
    return fits

# ------------------------=
# FUNC: experiment
# DESC: Freeze graph feedback and source fits, then measure transfer and context dependence.
# ------------------=
def experiment():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    ref = ROOT/'runs'/REFERENCE
    rep = ROOT/'runs'/REPLICA
    story = ROOT/'runs'/STORY
    context = ROOT/'runs'/FIT
    spec = read(story/'story.json')
    if (spec['events']!=digest(story/'events.npz') or spec['context']!=digest(context/'context.pt')
            or spec['code']!=digest(ROOT/'narrative.py')):
        raise ValueError('changed event data')
    events = Events(story/'events.npz')
    net = load(context)
    lex = Lexicon(run_file(paths(PARENT)[1]),PARENT['model'])
    blocked = set()
    for name in ('ecare-validation','snli-validation','piqa','rte','copa'):
        field = 'goal' if name=='piqa' else 'premise'
        blocked.update(map(normalized,table(name)[field].to_pylist()))
    train = list(examples('event',blocked))
    if seal(train)!=read(context/'fit.json')['event']['split']:
        raise ValueError('changed source data')
    credit,used = evidence(events,((*row,y) for row,y,v in train if not v and
                                    (2*y-1)*net.compare(*row)>0))
    np.savez_compressed(out/'credit.npz',credit=credit)
    graphs = [Graph(events,credit),Graph(events),Graph(events,credit,False)]
    source = [(q,y) for _,q,y in causal(True) if normalized(parse(q)[1]) not in blocked]
    folds = [int(hashlib.sha256(normalized(parse(q)[1]).encode()).hexdigest()[:8],16)%5 for q,_ in source]
    if seal(folds)!=spec['folds']:
        raise ValueError('changed folds')
    x = features(lex,net,events,graphs,[q for q,_ in source])
    fits = learn(x,np.array([2*y-1 for _,y in source]),np.array(folds))
    model = dict(build=out.name,feedback=used,positive=int((credit>0).sum()),negative=int((credit<0).sum()),
                 credit=digest(out/'credit.npz'),story=digest(story/'story.json'),context=spec['context'],
                 code=digest(ROOT/'activation.py'),fits=fits)
    (out/'activation.json').write_text(json.dumps(model,indent=2,allow_nan=False)+'\n')
    print('cv',{k:v['cv'] for k,v in fits.items()},flush=True)
    suite,confirm = trials(),sample()
    if protocol(suite)!=read(ref/'lock.json') or lock(confirm)!=read(rep/'lock.json'):
        raise ValueError('invalid test lock')
    result = dict(model=digest(out/'activation.json'),build=out.name,promoted=False,results={})
    old = ROOT/'runs'/'20261231T084747668686Z-13678'
    for folder,rows in [(ref,suite),(old,physical()),(rep,confirm)]:
        h,p = read(folder/'hermes.json'),read(run_file(folder, 'json'))
        if (fingerprint([q for _,q,_ in rows])!=h['sha256'] or h['sha256']!=p['sha256']
                or h['build']!=folder.name or len(h['logits'])!=len(rows) or len(p['margins'])!=len(rows)):
            raise ValueError('reference mismatch')
        for name in sorted({g for g,_,_ in rows}-{'rte','snli-validation'}):
            idx = [i for i,(g,_,_) in enumerate(rows) if name==g]
            qs = [rows[i][1] for i in idx]
            x = features(lex,net,events,graphs,qs)
            y = np.array([rows[i][2] for i in idx])
            arms = dict(parent=np.array(p['margins'])[idx],Hermes=np.array([a-b for a,b in h['logits']])[idx],
                        neural=x[:,11],story=x[:,:12]@spec['weights'])
            arms.update({k:x@v['weights'] for k,v in fits.items()})
            row = summarize(y,arms)
            print(name,{k:v['correct'] for k,v in row.items() if isinstance(v,dict)},flush=True)
            row['reference'] = folder.name
            row['keys'] = seal([rows[i] for i in idx])
            row['margins'] = {k:v.tolist() for k,v in arms.items()}
            result['results'][name] = row
    (out/'ablation.json').write_text(json.dumps(result,allow_nan=False,indent=2)+'\n')

if __name__=='__main__':
    experiment()
