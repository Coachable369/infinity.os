"""Out-of-domain physical commonsense transfer, with training-only model selection."""
from archive_paths import run_file
import json
import os
import random
import sys
import numpy as np
from transfer12 import causal, COPA, TRAIN_SHA
from standard import ROOT, read, digest, seal
from simverb import PARENT, paths, baseline
from verbal import Lexicon, causal_features
from verbal_study import summarize
from human_hermes import fingerprint

PIQA_SHA='f040e39ea88b7361a1c821c7feb5c95567433e51cd385dba8bc39636af4c87cb'
SEED=13961068

# ------------------------=
# FUNC: physical
# DESC: Sample before seeing the labels. Keep failed and tied answers in the denominator.
# ------------------=
def physical():
    import pyarrow.parquet as pq
    path = COPA.with_name('piqa.parquet')
    if digest(path)!=PIQA_SHA:
        raise ValueError('unverified PIQA')
    rows = random.Random(SEED).sample(pq.read_table(path).to_pylist(),192)
    items = []
    for r in rows:
        q = f"{r['goal']} Which is the more likely solution? A) {r['sol1']} B) {r['sol2']} Answer A or B."
        items.append(('physical',' '.join(q.split()),1-int(r['label'])))
    return items

# ------------------------=
# FUNC: choose
# DESC: Select a ridge fit on paired differences with disjoint folds and a shared cause/effect representation.
# ------------------=
def choose(lex):
    rows = causal(True)
    x = np.stack([causal_features(lex,q)[:12] for _,q,_ in rows])
    y = np.array([2*t-1 for _,_,t in rows])
    folds = np.random.default_rng(SEED).permutation(len(rows))%5
    settings = []
    for cols in ([6],[6,8],[6,8,9,10],list(range(6,12)),list(range(12))):
        for ridge in (10.,1.,.1,.01):
            z = x[:,cols]
            total = 0
            for k in range(5):
                test = folds==k
                a = z[~test]
                w = np.linalg.solve(a.T@a+np.eye(len(cols))*ridge,a.T@y[~test])
                total += int((y[test]*(z[test]@w)>0).sum())
            settings.append(dict(cv=total,columns=cols,ridge=ridge))
    selected = max(settings,key=lambda v:v['cv'])
    cols = selected['columns']
    z = x[:,cols]
    w = np.zeros(12)
    w[cols] = np.linalg.solve(z.T@z+np.eye(len(cols))*selected['ridge'],z.T@y)
    return dict(train=TRAIN_SHA,seed=SEED,settings=settings,selected=selected,weights=w.tolist())

# ------------------------=
# FUNC: run
# DESC: Save frozen coefficients before reading transfer cases. No target-domain adaptation.
# ------------------=
def run(ref):
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    lex = Lexicon(run_file(paths(PARENT)[1]),PARENT['model'])
    evidence = choose(lex)
    print(evidence['selected'],flush=True)
    (out/'fit.json').write_text(json.dumps(evidence,indent=2,allow_nan=False)+'\n')
    items = physical()
    prompts = [q for _,q,_ in items]
    if len(set(prompts))!=192:
        raise ValueError('duplicate example')
    info = dict(build=out.name,seed=SEED,sha256=PIQA_SHA,keys=seal(items),fit=digest(out/'fit.json'))
    (out/'lock.json').write_text(json.dumps(info,indent=2)+'\n')
    baseline(prompts,out)
    from transfer12 import sheet,protocol
    lock = read(ref/'lock.json')
    previous = sheet(lock['seed'])
    if lock!=protocol(previous,lock['seed']):
        raise ValueError('changed causal prompts')
    for name,rows,folder in [('physical',items,out),('causal',previous,ref)]:
        orig,hermes = read(run_file(folder, 'json')),read(folder/'hermes.json')
        if fingerprint([q for _,q,_ in rows])!=orig['sha256'] or orig['sha256']!=hermes['sha256']:
            raise ValueError('unmatched prompts')
        keep = [i for i,(g,_,_) in enumerate(rows) if g==name]
        y = np.array([rows[i][2] for i in keep])
        control = np.array(orig['margins'])[keep]
        h = np.array([a-b for a,b in hermes['logits']])[keep]
        pred = np.array([causal_features(lex,rows[i][1])[:12]@evidence['weights'] for i in keep])
        info[name] = summarize(y,dict(parent=control,Hermes=h,candidate=pred))
        print(name,info[name],flush=True)
        info[name]['margins'] = pred.tolist()
    (out/'transfer.json').write_text(json.dumps(info,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    run(ROOT/'runs'/sys.argv[1])
