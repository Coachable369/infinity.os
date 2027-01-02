"""CPU trial of a separately trained readout and opt-in learned dependency composition."""
from archive_paths import run_file
import json
import os
import sys
import numpy as np
from standard import ROOT, BIN, probe, digest, read, seal
from simverb import PARENT, paths
from transfer12 import causal, sheet, protocol, TRAIN_SHA
from verbal import Lexicon, causal_features, train, predict
from verbal_study import summarize

# ------------------------=
# FUNC: evaluate
# DESC: Route by input alone. Retain the original margin when an experimental operator abstains.
# ------------------=
def evaluate(lex,head,prompts):
    bank,model = paths(PARENT)
    scores = probe([BIN/'assess',run_file(model),bank/'core.bin',PARENT['bank']],'dependencies',prompts,1)
    for i,q in enumerate(prompts):
        features = causal_features(lex,q)
        if features is not None:
            value = features@head['causal']
        else:
            value = predict(lex,head['weights'],q)
        if value is not None and value!=0:
            scores[i] = float(value)
    return scores

# ------------------------=
# FUNC: experiment
# DESC: Learn option comparisons from the training split only. Verify model, input and reference integrity.
# ------------------=
def experiment(ref,src):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,flush=True)
    if digest(src/'head.json')!='ec3f07c04eec829383560156e0e005997ab0c01879e70c8bf80dbf2b7bea7a11':
        raise ValueError('changed semantic readout')
    head = read(src/'head.json')
    lex = Lexicon(run_file(paths(PARENT)[1]),head['model'])
    training = causal(True)
    x = np.stack([causal_features(lex,q) for _,q,_ in training])
    y = np.array([label for _,_,label in training])
    w = train(np.vstack((x,-x)),np.r_[y,1-y])
    head.update(causal=w[1:].tolist(),copa_train=TRAIN_SHA)
    (folder/'candidate.json').write_text(json.dumps(head,allow_nan=False,indent=2)+'\n')
    lock = read(ref/'lock.json')
    rows = sheet(lock['seed'])
    if protocol(rows,lock['seed'])!=lock or {q for _,q,_ in rows}&{q for _,q,_ in training}:
        raise ValueError('changed lock or split overlap')
    a,b = read(run_file(ref, 'json')),read(ref/'hermes.json')
    if a['sha256']!=lock['prompts'] or b['sha256']!=a['sha256'] or b['build']!=ref.name:
        raise ValueError('wrong comparison')
    prompts = [q for _,q,_ in rows]
    arms = dict(parent=np.array(a['margins']),Hermes=np.array([l-r for l,r in b['logits']]),
                candidate=np.array(evaluate(lex,head,prompts)))
    labels = np.array([label for _,_,label in rows])
    report = dict(build=folder.name,reference=ref.name,head=digest(folder/'candidate.json'),
                  protocol=lock,results={},margins={k:v.tolist() for k,v in arms.items()})
    for domain in sorted({g for g,_,_ in rows}):
        mask = np.array([g==domain for g,_,_ in rows])
        report['results'][domain] = summarize(labels[mask],{k:v[mask] for k,v in arms.items()})
    print(report['results'])
    (folder/'transfer.json').write_text(json.dumps(report,allow_nan=False,indent=2)+'\n')

if __name__=='__main__':
    experiment(*(ROOT/'runs'/v for v in sys.argv[1:]))
