"""Evaluate frozen sentence heads against a locked, matched CPU run. Never promote."""
from archive_paths import run_file
import json
import os
import sys

import numpy as np
import torch

from language12 import trials,protocol,FILES,SEED
from standard import ROOT, read, digest, seal
from simverb import PARENT, paths
from verbal import Lexicon
from contextual import Specialist,parse
from verbal_study import summarize
from cross_domain import physical

REFERENCE = '20261231T090339981215Z-15014'

# ------------------------=
# FUNC: score
# DESC: Measure sentence understanding and an ablation with all premise information removed.
# ------------------=
def score(net,rows,parent,hermes):
    values,empty,swaps,shuffled = [],[],[],[]
    parsed = [parse(q) for _,q,_ in rows]
    for i,(kind,p,a,b,sign) in enumerate(parsed):
        values.append(sign*net.compare(kind,p,a,b))
        empty.append(sign*net.compare(kind,'unknown',a,b))
        shuffled.append(sign*net.compare(kind,parsed[i-1][1],a,b))
        if b:
            swaps.append(abs(values[-1]+net.compare(kind,p,b,a)))
    if max(swaps,default=0)>1e-5:
        raise ValueError('order sensitivity')
    y = np.array([k for _,_,k in rows])
    arms = dict(parent=parent,Hermes=hermes,candidate=values,without_premise=empty,shuffled=shuffled)
    result = summarize(y,{k:np.array(v) for k,v in arms.items()})
    result['max_swap_residual'] = max(swaps,default=None)
    result['majority'] = int(max(y.sum(),len(y)-y.sum()))
    result['margins'] = arms
    return result

# ------------------------=
# FUNC: load
# DESC: Validate paired checkpoint identity and training manifest before CPU-only inference.
# ------------------=
def load(folder):
    torch.set_num_threads(1)
    spec = read(folder/'fit.json')
    if (spec['build']!=folder.name or spec['parent']!=PARENT['model'] or spec['device']!='cpu'
        or spec['weights']!=digest(folder/'context.pt') or spec['files']!=FILES or spec['seed']!=SEED
        or spec['encoder']!=digest(ROOT/'contextual.py')):
        raise ValueError('incompatible weights')
    lex = Lexicon(run_file(paths(PARENT)[1]),PARENT['model'])
    return Specialist(lex,folder/'context.pt',PARENT['model'])

# ------------------------=
# FUNC: run
# DESC: Verify references before scoring, separating repeated panels from previously unmeasured inputs.
# ------------------=
def run(folder):
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    ref = ROOT/'runs'/REFERENCE
    rows = trials()
    lock = protocol(rows)
    net = load(folder)
    if read(ref/'lock.json')!=lock:
        raise ValueError('changed prompts or keys')
    result = dict(build=out.name,training=read(folder/'fit.json'),reference=ref.name,lock=lock,
                  promoted=False,results={})
    for src,batch in [(ref,rows),(ROOT/'runs'/'20261231T084747668686Z-13678',physical())]:
        from human_hermes import fingerprint
        h,p = read(src/'hermes.json'),read(run_file(src, 'json'))
        if (h['build']!=src.name or h['sha256']!=p['sha256']
            or h['sha256']!=fingerprint([q for _,q,_ in batch])
            or len(h['logits'])!=len(batch) or len(p['margins'])!=len(batch)):
            raise ValueError('not paired')
        if src!=ref and seal(batch)!=read(ROOT/'bench/results/candidate12/physical.json')['keys']:
            raise ValueError('physical key drift')
        for name in sorted({g for g,_,_ in batch}):
            indices = [i for i,(g,_,_) in enumerate(batch) if g==name]
            data = score(net,[batch[i] for i in indices],[p['margins'][i] for i in indices],
                         [h['logits'][i][0]-h['logits'][i][1] for i in indices])
            print(name,{k:v for k,v in data.items() if k!='margins'},flush=True)
            result['results'][name] = data
    (out/'language.json').write_text(json.dumps(result,allow_nan=False,indent=2)+'\n')

if __name__=='__main__':
    run(ROOT/'runs'/sys.argv[1])
