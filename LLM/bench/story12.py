"""Fit transition weights without exposing any target validation scores."""
from archive_paths import run_file
import hashlib
import json
import os
import sys

import numpy as np
import pyarrow.parquet as pq
from score_language12 import load
from language12 import normalized, table
from transfer12 import causal, TRAIN_SHA, COPA
from standard import ROOT, digest, seal
from simverb import PARENT, paths
from contextual import parse
from verbal import Lexicon
from narrative import Events, transitions, select

STORIES = 'dd9296c623818e0019f21d954de5dc5839884ab009b176dc63cbf7e3cbb312db'

# ------------------------=
# FUNC: train
# DESC: Exclude matching premises and freeze the transition model before evaluating generalization.
# ------------------=
def train(folder):
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    net = load(folder)
    lex = Lexicon(run_file(paths(PARENT)[1]),PARENT['model'])
    path = COPA.with_name('stories.parquet')
    if digest(path)!=STORIES:
        raise ValueError('story drift')
    blocked = set()
    for name in ('ecare-validation','snli-validation','piqa','rte','copa'):
        field = 'goal' if name=='piqa' else 'premise'
        blocked.update(map(normalized,table(name)[field].to_pylist()))
    stats = transitions(pq.read_table(path)['text'].to_pylist(),blocked,normalized)
    np.savez_compressed(out/'events.npz',**stats)
    model = Events(out/'events.npz')
    x,y,fold = [],[],[]
    for _,q,key in causal(True):
        kind,p,a,b,_ = parse(q)
        if normalized(p) in blocked:
            continue
        fold.append(int(hashlib.sha256(normalized(p).encode()).hexdigest()[:8],16)%5)
        x.append(model.features(lex,net,kind,p,a,b))
        y.append(2*key-1)
    result = select(np.stack(x),np.array(y),np.array(fold))
    result.update(build=out.name,stories=STORIES,used=stats['used'],edges=len(stats['keys']),
                  context=digest(folder/'context.pt'),train=TRAIN_SHA,count=len(x),folds=seal(fold),
                  events=digest(out/'events.npz'),code=digest(ROOT/'narrative.py'))
    print(result['best'],result['weights'],result['used'],result['edges'],flush=True)
    (out/'story.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    train(ROOT/'runs'/sys.argv[1])
