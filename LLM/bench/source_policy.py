"""Measure the actual citation policy including nonanswers, independent of forced-ranking quality."""
from pathlib import Path
import json
import os
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from wikiqa import load
from grounded import Library, MODEL, SELECTION, Worker, ROOT

# ------------------------=
# FUNC: run
# DESC: Exercise both retrieval routes with identical acceptance filters and score only row identities.
# ------------------=
def run():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    path = folder/'passages.txt'
    orders = {'bm25':{},'routed':{}}
    worker = Worker(MODEL/'ariaes.bin',SELECTION['sha256'])
    groups = load('test')
    rejected = []
    del groups['Q2940']
    try:
        for k,rows in groups.items():
            path.write_text('\n'.join(r[1] for r in rows))
            try:
                library = Library(path)
            except ValueError:
                rejected.append(k)
                for picks in orders.values():
                    picks[k] = None
                continue
            if len(library.lines)!=len(rows):
                raise ValueError(k)
            for mode in ('routed','bm25'):
                if mode=='bm25':
                    library.short = False
                result = library.ask(rows[0][0],worker)
                orders[mode][k] = result['sources'][0]['line']-1 if result['matched'] else None
    finally:
        path.unlink(missing_ok=True)
        worker.close()
    metrics = {}
    supported = {k for k,rows in groups.items() if any(r[2] for r in rows)}
    for mode,picks in orders.items():
        returned = {k:v for k,v in picks.items() if v is not None}
        ok = sum(groups[k][v][2] for k,v in returned.items())
        metrics[mode] = dict(correct=ok,returned=len(returned),precision=ok/len(returned),
                             unsupported_returned=len(returned.keys()-supported))
    out = dict(build=folder.name,questions=len(groups),answerable=len(supported),metrics=metrics,
               rejected=rejected,indices=orders)
    (folder/'policy.json').write_text(json.dumps(out)+'\n')
    print(folder,metrics)

if __name__=='__main__':
    run()
