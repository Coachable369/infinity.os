"""Build a file-backed provenance dashboard from Ariaes's separate learning experiments."""
import argparse
import csv
import json
from pathlib import Path
import numpy as np
from score import contrast

STAGES=(0,10,100,1000,10000)
STRATA=('same','transfer','remix','unseen4')

# ------------------------=
# FUNC: read
# DESC: Read a local checkpoint without opening any live experience database.
# ------------------=
def read(path):
    return json.loads(path.read_text())

# ------------------------=
# FUNC: paired
# DESC: Pair each procedural control by the shared base problem, including its four variants.
# ------------------=
def paired(hits):
    rows={k:np.asarray(v,dtype=float).reshape(32,4) for k,v in hits.items()}
    if not all(np.isin(v,[0,1]).all() for v in rows.values()):
        raise ValueError('nonbinary outcomes')
    tests={}
    for k,v in rows.items():
        if k=='full':
            continue
        for i,g in enumerate((*STRATA,'all')):
            a,b=[r.mean(axis=1) if g=='all' else r[:,i] for r in (rows['full'],v)]
            t=contrast(a,b)
            tests[k+'/'+g]=dict(t,recovered=int(((a>b) if i<4 else (rows['full']>v)).sum()),
                                     lost=int(((a<b) if i<4 else (rows['full']<v)).sum()))
    high=0.
    for i,t in enumerate(sorted(tests.values(),key=lambda x:x['p'])):
        high=max(high,min(1.,(len(tests)-i)*t['p']))
        t['holm']=high
    return tests

# ------------------------=
# FUNC: dashboard
# DESC: Join checkpoint evidence and expose individual causal interventions for inspection.
# ------------------=
def dashboard(curve,language,vocab,functional,out):
    retention=read(language/'guarded-retention.json')
    words=read(vocab/'transfer.json')
    example=read(functional/'functional.json')
    detail={}
    rows=[]
    lines=['# Verified experience · separate from OGCI','',
           '|Exposures|Full /128|Frozen|DAM|Central|Same /32|Transfer|Remix|New depth|Words /128|Causal /12|Retained /32|',
           '|---:|'+'---:|'*11]
    for n in STAGES:
        s=read(curve/f'stage{n}.json')
        y=read(language/f'e{n}.json')['metrics']
        totals={k:sum(v) for k,v in s['hits'].items()}
        if totals!=s['total']:
            raise ValueError('unreconciled stage')
        for k,v in s['hits'].items():
            stat=np.array([x[:6] for x in s['stats'][k]],dtype=float)
            if stat.shape!=(128,6):
                raise ValueError('invalid trace dimensions')
            rows.append([n,k,totals[k],*[sum(v[i::4]) for i in range(4)],*stat.mean(axis=0)])
        strata=[sum(s['hits']['full'][i::4]) for i in range(4)]
        counts=[n,*[totals[k] for k in ('full','release','DAM','central')],*strata,
                words[str(n)]['correct_both'],y['guarded']['scores']['total']['correct'],retention[str(n)]['top1']]
        lines.append('|'+'|'.join(map(str,counts))+'|')
        detail[n]=dict(totals=totals,tests=paired(s['hits']),examples=s['audit'],bytes=s['disk'],
                       training=s['training'],words=words[str(n)],retention=retention[str(n)],
                       causal={k:v['scores']['total'] for k,v in y.items()})
    stages={k:example[k] for k in ('initial','positive','negative','consolidated')}
    lines+=['','## Controlled intervention','','|State|Specialists|Chosen operations|Cycles|','|---|---|---|---:|']
    for k,s in stages.items():
        lines.append(f"|{k}|{s['experts']}|{s['program']}|{s['cycles']}|")
    lines+=['','Checkpoint panels change. Compare arms within each row. Word probes reuse 128 directional terms. Causal and retention measures come from separate cohorts.',
            'See provenance.json for individual pathway credits, counterfactual selections and paired uncertainty. Examples accumulate across checkpoints.']
    out.mkdir(parents=True,exist_ok=False)
    (out/'learning.md').write_text('\n'.join(lines)+'\n')
    (out/'provenance.json').write_text(json.dumps(dict(stages=detail,intervention=stages,restart=read(vocab/'restart.json')),indent=2,allow_nan=False))
    with (out/'learning.csv').open('w',newline='') as f:
        w=csv.writer(f)
        w.writerow(['exposures','arm','correct',*STRATA,'mean_ms','mean_cpu_ms','activations','cycles','depth','retrieved'])
        w.writerows(rows)
    print('\n'.join(lines))

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('out',type=Path)
    p.add_argument('--sources',nargs=4,type=Path,metavar=('CURVE','LANGUAGE','WORDS','FUNCTIONAL'))
    p.add_argument('--checkpoint',type=int,choices=STAGES)
    p.add_argument('--item',type=int)
    args=p.parse_args()
    if args.sources:
        dashboard(*args.sources,args.out)
    elif args.checkpoint is not None:
        state=read(args.out/'provenance.json')['stages'][str(args.checkpoint)]
        if args.item is not None:
            state=[event for event in state['examples'] if event['item']==args.item and event['n']==args.checkpoint]
        print(json.dumps(state,indent=2))
    else:
        print((args.out/'learning.md').read_text())
