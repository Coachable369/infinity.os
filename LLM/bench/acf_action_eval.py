"""Fit the action readout on different goals from the graph. Score both locked halves only after sealing."""
from archive_paths import run_file
import json
import os
from pathlib import Path
import random
import resource
import sys
import time

import numpy as np
from acf_actions import ROOT, OUT, PIN, read, digest, split, protocol, seal, parse_task
from acf_route_check import paired
from acf.graph import canonical
from experimental12 import Research
from fabric_actions import Actions,fit_graph,scramble

# ------------------------=
# FUNC: fit
# DESC: Use identical ridge regularization for all pairwise readouts. No positional intercept.
# ------------------=
def fit(x,y,columns):
    z = x[:,columns]
    s = np.maximum(.03,np.sqrt((z*z).mean(axis=0)))
    z = z/s
    w = np.zeros(x.shape[1])
    w[columns] = np.linalg.solve(z.T@z+np.eye(z.shape[1])*250,z.T@y)/s
    if not np.isfinite(w).all():
        raise ValueError('invalid action fit')
    return w

# ------------------------=
# FUNC: summary
# DESC: Pair every outcome, count abstentions in the denominator and evaluate the full graph against controls.
# ------------------=
def summary(pred,labels,mask):
    counted = {k:(v[mask]*labels[mask]>0).astype(int).tolist() for k,v in pred.items()}
    return dict(n=int(mask.sum()),correct={k:sum(v) for k,v in counted.items()},
                coverage={k:int(np.count_nonzero(v[mask])) for k,v in pred.items()},
                paired={k:paired(counted['actions'],v) for k,v in counted.items() if k!='actions'})

# ------------------------=
# FUNC: run
# DESC: Cross-check all panel and source identities before evaluating the frozen association policy.
# ------------------=
def run(ref):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    lock = read(ref/'actions.json')
    train,parts = split(lock['seed'])
    rows = sum(parts,[])
    spec = dict(protocol(rows),seed=lock['seed'],code=digest(ROOT/'bench/acf_actions.py'),
                train=seal(train),samples=len(train),build=ref.name,panels=list(map(seal,parts)),source=PIN)
    if lock!=spec:
        raise ValueError('split mismatch')
    base = Research()
    random.Random(1902).shuffle(train)
    cut = len(train)//2
    start = time.process_time()
    graph,prior = fit_graph(train[:cut])
    models = [Actions(base.lex,g,prior) for g in (graph,scramble(graph,1551))]
    data = train[cut:]
    features = []
    for model in models:
        features.append(np.stack([model.evidence(p,a,b)[0] for p,a,b,_ in data]))
    y = np.array([sign for *_,sign in data])
    width = features[0].shape[1]
    arms = {'actions':list(range(width)), 'no_edges':[0,*range(5,width)],
            'unigram':[0], 'edges_only':[1,2,3,4], 'scrambled':list(range(width))}
    weights = {k:fit(features[int(k=='scrambled')],y,cols) for k,cols in arms.items()}
    package = dict(format=1,model=lock['parent'],bank=lock['bank'],graph=graph.export(),prior=prior,
                   weights=weights['actions'].tolist())
    binary = canonical(package)
    (folder/'pathways.json').write_bytes(binary)
    record = dict(build=folder.name,reference=ref.name,split=digest(ref/'actions.json'),
                  files={str(p.relative_to(ROOT)):digest(p) for p in
                         (Path(__file__).resolve(), ROOT/'fabric_actions.py',ROOT/'contextual.py',OUT/'recheck.json')},
                  graph_fit=cut,readout_fit=len(data),edges=graph.size,bytes=len(binary),
                  status='experimental',promoted=False,model=digest(folder/'pathways.json'),
                  controls=seal({k:v.tolist() for k,v in weights.items()}),fit_cpu_s=time.process_time()-start)
    (folder/'lock.json').write_bytes(canonical(record))
    print('sealed',record,flush=True)
    models[0],weights["actions"] = Actions.load(base,folder/"pathways.json",record["model"])
    inputs = [q for _,q,_ in rows]
    goals = [parse_task(q)[0] for q in inputs]
    start = time.process_time()
    measurements = [models[0].evidence(g.intent,*g.options) for g in goals]
    x = np.stack([v for v,_ in measurements])
    pred = dict(actions=x@weights['actions'])
    record['batch_cpu_s'] = time.process_time()-start
    randomized = np.stack([models[1].evidence(g.intent,*g.options)[0] for g in goals])
    for name,w in weights.items():
        if name!='actions':
            pred[name] = (randomized if name=='scrambled' else x)@w
    pred['static'] = x[:,11]
    pred['context12'] = np.array(base.batch(inputs))
    h,o = read(ref/'hermes.json'),read(run_file(ref, 'json'))
    if h['build']!=ref.name or h['sha256']!=lock['prompts'] or o['sha256']!=lock['prompts']:
        raise ValueError('reference drift')
    pred['Hermes'] = np.array([a-b for a,b in h['logits']])
    pred['native'] = np.array(o['margins'])
    if any(v.shape!=(len(rows),) or not np.isfinite(v).all() for v in pred.values()):
        raise ValueError('invalid response')
    for g,s in zip(goals,pred['actions'],strict=True):
        choice = models[0].choose(g,weights['actions'])
        if choice!=(None if abs(s)<1e-8 else int(s<0)):
            raise ValueError('deployment disagreement')
    for k in arms:
        pred[k][abs(pred[k])<1e-8] = 0.
    labels = np.array([1-2*y for _,_,y in rows])
    mask = np.arange(len(rows))<len(parts[0])
    unseen = np.array([hits==0 for _,hits in measurements])
    record.update(hermes_seconds=h['seconds'],rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                  predictions={k:np.sign(v).astype(int).tolist() for k,v in pred.items()},
                  sections={k:summary(pred,labels,m) for k,m in
                            [('first',mask),('replica',~mask),('all',mask|~mask),('no_retained_arc',unseen)]})
    for name,v in record['sections'].items():
        print(name,v['n'],v['correct'],v['paired']['context12'],v['paired']['no_edges'])
    (folder/'actions.json').write_text(json.dumps(record,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    run(ROOT/'runs'/sys.argv[1])
