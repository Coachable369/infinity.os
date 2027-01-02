"""Measure exact top-one pruning on answerable and unanswerable questions, with no parameter refit."""
from pathlib import Path
import os
import json
import sys
import time
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from retrieval import ROOT, Index, Worker, best_evidence
from wikiqa import load

# ------------------------=
# FUNC: verify
# DESC: Require identical native winners, ties and retained reference decisions for all scored queries.
# ------------------=
def verify():
    packaged = ROOT/'artifacts/grounding'
    selection = json.loads((packaged/'selection.json').read_bytes())
    report = json.loads((ROOT/'bench/results/grounding/report.json').read_bytes())
    if selection!=report['selection'] or not report['pass']:
        raise ValueError('unmatched policy')
    gold = report['results']['fusion']['choices']
    actual = {}
    rows = [(k,g[0][0],Index([a for _,a,_ in g])) for k,g in load('test').items() if k not in report['excluded']]
    stats = {}
    worker = Worker(packaged/'ariaes.bin',selection['sha256'])
    try:
        for prune in (False,True,True,False):
            elapsed = count = saved = 0
            decisions = {}
            for k,q,index in rows:
                start = time.perf_counter_ns()
                i,tie,n,skip = best_evidence(index,q,worker,selection,prune=prune)
                elapsed += time.perf_counter_ns()-start
                count += n
                saved += skip
                decisions[k] = (i,tie)
            if actual and decisions!=actual:
                raise ValueError('pruned output mismatch')
            actual = decisions
            stats.setdefault('bounded' if prune else 'full',[]).append(dict(ns=elapsed,rows=count,kv_saved=saved))
    finally:
        worker.close()
    if {k:actual[k][0] for k in gold}!=gold:
        raise ValueError('reference decision changed')
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    result = dict(build=out.name,questions=len(rows),reference=len(gold),same_decisions=True,timings=stats)
    (out/'pruning.json').write_text(json.dumps(result,indent=2)+'\n')
    print(result)

if __name__=='__main__':
    verify()
