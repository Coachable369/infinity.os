"""Paired projection costs. Verify the frozen parent and measure the experimental branch separately."""
import json
import os
from standard import ROOT,BIN,panel,read
from simverb import PARENT
from visual12 import resident
from human_hermes import fingerprint

if __name__=='__main__':
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    qs = [q for t in panel()[0] if t.section=='R' for q in t.prompts]
    old = read(ROOT/'bench/results/candidate12/visual.json')
    if fingerprint(qs)!=old['prompts']:
        raise ValueError('visual input drift')
    run = dict(build=out.name,prompts=old['prompts'])
    for mode in ('binary','joint'):
        row = resident(BIN/'assess',PARENT,qs,mode)
        run[mode] = row
        print(mode,row['median_ms'],row['p95_ms'],flush=True)
    if run['binary']['margins']!=old['trials']['optimized']['margins']:
        raise ValueError('changed parent')
    run['regressions'] = [k for k in ('median_ms','p95_ms') if run['joint'][k]>run['binary'][k]]
    (out/'latency.json').write_text(json.dumps(run,indent=2,allow_nan=False)+'\n')
    if run['regressions']:
        raise SystemExit(1)
