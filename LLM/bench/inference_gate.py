"""Measure completed, unrestricted native predictions and paired wall time on resident CPU models."""
from archive_paths import run_file
import os
import statistics
from unittest.mock import patch
from chat import run as native
from standard import read, ROOT
from quality import vocabulary

# ------------------------=
# FUNC: compare_generation
# DESC: Require preserved completion quality and bounded median CPU cost over interleaved trials.
# ------------------=
def compare_generation(sheet,baseline,model,candidate):
    prompts = [(q,'A' if y else 'B',k) for k,q,y in sheet['items']]
    prompts.extend((q,chr(97+y),'coding') for q,y in sheet['speed'][3:67])
    prompts.extend((q,None,'ordinary') for case in read(ROOT/'bench/scenarios.json') for q,*_ in case)
    cases = [[[q]] for q,_,_ in prompts]
    ids = vocabulary('recall')
    trials = [[],[]]
    for i in [0,1,1,0,0,1]:
        path = (baseline,candidate)[i]
        env = dict(ARIAES_RECALL_MODEL=str(run_file((model,candidate)[i])),ARIAES_RECALL_BANK=str(path/'core.bin'),
                   ARIAES_RECALL_SHA256=read(path/'core.json')['sha256'])
        with patch.dict(os.environ,env):
            data = native('recall',cases,quiet=True)
        scores = {}
        for row,(_,label,k) in zip(data['rows'],prompts,strict=True):
            if row['source'] not in ('neural','declined'):
                raise ValueError('unexpected assistance')
            group = scores.setdefault(k,dict(n=0,completed=0,correct=0))
            group['n']+=1
            group['completed']+=int(row['complete'])
            if label:
                group['correct']+=int(row['complete'] and row['class_id']==ids[label])
        trials[i].append(dict(scores=scores,elapsed_ms=sum(row['ms'] for row in data['rows']),
                              rss=data['peak_bytes'],load_ms=data['load_ms']))
    before,after = [statistics.median(v['elapsed_ms'] for v in seq) for seq in trials]
    if before<=0 or after<=0 or any(x['scores']!=seq[0]['scores'] for seq in trials for x in seq):
        raise ValueError('inconsistent inference')
    losses = []
    for k,v in trials[0][0]['scores'].items():
        other = trials[1][0]['scores'][k]
        for field in ['correct','completed']:
            if other[field]<v[field]:
                losses.append([k,field,v[field],other[field]])
    return dict(trials=trials,elapsed_ms=[before,after],regressions=losses,passed=not losses and after<=before)
