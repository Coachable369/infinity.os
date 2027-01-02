"""Score a frozen OGCI v1 run. The respondent never needs the key file."""
from collections import Counter,defaultdict
from pathlib import Path
import argparse
import csv
import json
import math
import numpy as np
from bank import digest

# ------------------------=
# FUNC: load
# DESC: Refuse changes to the commitments, scorer and answer books.
# ------------------=
def load(directory,pin):
    if digest(directory/'lock.json')!=pin:
        raise ValueError('wrong lock')
    info=json.loads((directory/'lock.json').read_text())
    for base,fields in [(directory,'files'),(Path(__file__).parent,'code')]:
        for key,expected in info[fields].items():
            if digest(base/key)!=expected:
                raise ValueError(key)
    return info,json.loads((directory/'keys.json').read_text())

# ------------------------=
# FUNC: confidence
# DESC: Calibrate absolute margin on validation only, with beta(1,1) smoothing.
# ------------------=
def confidence(keys,preds):
    cells=[[1,2] for _ in range(5)]
    pairs=[]
    for q,v in zip(keys,preds,strict=True):
        if q['split'] not in ('validation','final'):
            continue
        if type(v) not in (float,int) or not math.isfinite(v):
            raise ValueError('expected finite binary margin')
        i=sum(abs(v)>k for k in (0,.25,1,3))
        hit=int((1-2*q['key'])*v>0)
        if q['split']=='validation':
            cells[i][0]+=hit
            cells[i][1]+=1
        else:
            pairs.append((i,hit))
    estimates=[0. if not j else a/b for j,(a,b) in enumerate(cells)]
    curve=[]
    for j,prob in enumerate(estimates):
        ys=[h for i,h in pairs if i==j]
        if ys:
            curve.append(dict(n=len(ys),calibration_n=cells[j][1]-2,p=prob,accuracy=sum(ys)/len(ys)))
    return dict(curve=curve,brier=sum((estimates[i]-h)**2 for i,h in pairs)/len(pairs),
                ece=sum(v['n']*abs(v['p']-v['accuracy']) for v in curve)/len(pairs))

# ------------------------=
# FUNC: interval
# DESC: Return the mean and percentile interval over family-level resamples in points.
# ------------------=
def interval(x):
    rng=np.random.default_rng(4417)
    sample=rng.choice(x,(10000,len(x))).mean(axis=1)
    return np.round(100*np.array([np.mean(x),*np.quantile(sample,[.025,.975])]),4).tolist()

# ------------------------=
# FUNC: contrast
# DESC: Test paired family differences with two-sided random signs.
# ------------------=
def contrast(x,y):
    d=np.array(x)-np.array(y)
    rng=np.random.default_rng(7231)
    sims=(rng.choice([-1,1],(10000,len(d)))*d).sum(axis=1)
    p=(1+int((np.abs(sims)>=abs(d.sum())-1e-10).sum()))/10001
    return dict(effect=interval(d),p=p,wins=int((d>0).sum()),losses=int((d<0).sum()),
                detectable_pp=round(100*2.802*d.std(ddof=1)/math.sqrt(len(d)),3))

# ------------------------=
# FUNC: correct
# DESC: Give no credit for abstention, invalid open responses or ties.
# ------------------=
def correct(keys,preds):
    out=[]
    for q,p in zip(keys,preds,strict=True):
        if isinstance(q['key'],str):
            if not isinstance(p,str):
                raise ValueError('open response required')
            out.append(int(p.strip().rstrip('.').replace(',','')==q['key']))
        else:
            if type(p) not in (int,float) or not math.isfinite(p):
                raise ValueError('finite margin required')
            out.append(int((1-2*q['key'])*p>0))
    return out

# ------------------------=
# FUNC: profile
# DESC: Aggregate paired controls, strata, public diagnostics and compute tradeoffs.
# ------------------=
def profile(keys,run):
    pred=run['predictions']
    hits=correct(keys,pred)
    data=defaultdict(list)
    diag=defaultdict(list)
    groups=defaultdict(list)
    pairs=[]
    totals=Counter()
    for i,(row,h) in enumerate(zip(keys,hits,strict=True)):
        kind=row['split']
        if kind=='reverse':
            j=row['parent']
            pairs.append((hits[j],h,int(pred[j]*pred[i]<0),int(pred[j]*pred[i]>0)))
        elif kind=='final':
            data[(row['faculty'],row['family'])].append(h)
            for attr in ('tier','seed'):
                groups[attr+str(row[attr])].append(h)
            totals.update(hits=h,answered=int(pred[i]!=0),points=h*row['tier'],max=row['tier'])
        elif kind=='public':
            diag[row['family']].append(h)
    if len(data)!=48 or not all(len(v)==50 for v in data.values()) or len(pairs)!=240:
        raise ValueError('incomplete form')
    family={f+'/'+k:sum(v)/len(v) for (f,k),v in sorted(data.items())}
    byfaculty={f:interval([v for k,v in family.items() if k.startswith(f+'/')]) for f in sorted(set(k[0] for k in data))}
    if len(byfaculty)!=12:
        raise ValueError('faculty mismatch')
    evidence=dict(run['resources'])
    if evidence.get('cpu'):
        evidence['all_correct_per_cpu_s']=sum(hits)/evidence['cpu']
    return dict(ogci=interval(list(family.values())),correct=totals['hits'],answered=totals['answered'],
                faculty=byfaculty,families=family,difficulty_weighted=100*totals['points']/totals['max'],
                strata={k:[sum(v),len(v)] for k,v in groups.items()},
                orders=dict(original=sum(a for a,b,c,d in pairs),reverse=sum(b for a,b,c,d in pairs),
                            both=sum(a*b for a,b,c,d in pairs),invariant=sum(c for a,b,c,d in pairs),
                            flipped=sum(d for a,b,c,d in pairs),n=len(pairs)),
                calibration=confidence(keys,pred),public={k:[sum(v),len(v)] for k,v in diag.items()},
                resources=evidence)

# ------------------------=
# FUNC: report
# DESC: Export machine-readable profiles, paired tests and a human-readable scorecard.
# ------------------=
def report(directory,pin,paths,out):
    lock,keys=load(directory,pin)
    scores={}
    for path in paths:
        run=json.loads(path.read_text())
        if run['inputs']!=lock['files']['inputs.json'] or run['model'] in scores:
            raise ValueError('unmatched inputs or duplicate model')
        scores[run['model']]=profile(keys,run)
    tests={}
    if 'Ariaes' in scores:
        for k,x in scores.items():
            if k!='Ariaes':
                tests[k]=contrast(list(scores['Ariaes']['families'].values()),list(x['families'].values()))
    high=0.
    for i,v in enumerate(sorted(tests.values(),key=lambda a:a['p'])):
        high=max(high,min(1.,(len(tests)-i)*v['p']))
        v['holm']=high
    out.mkdir(parents=True,exist_ok=False)
    (out/'profiles.json').write_text(json.dumps(dict(pin=pin,scores=scores,tests=tests),indent=2,allow_nan=False))
    with (out/'faculties.csv').open('w') as f:
        w=csv.writer(f)
        w.writerow(['model','faculty','percent','low','high'])
        for k,v in scores.items():
            for name,a in dict(Overall=v['ogci'],**v['faculty']).items():
                w.writerow([k,name,*a])
    lines=['# OGCI 1.0 · internal assessment','',f'Commitment \x60{pin}\x60','',
           '|Model|Correct / 2,400|OGCI|95% family interval|Both orders / 240|Adjusted p vs Ariaes|',
           '|---|---:|---:|---:|---:|---:|']
    for k,v in scores.items():
        m,l,h=v['ogci']
        lines.append(f"|{k}|{v['correct']}|{m:.2f}|{l:.2f}–{h:.2f}|{v['orders']['both']}|{tests.get(k,{}).get('holm','—')}|")
    lines+=['','Equal faculty weights. Missing answers score zero. Paired two-sided family sign flips with Holm correction. Public probes are separate. No human IQ conversion.']
    (out/'report.md').write_text('\n'.join(lines)+'\n')
    print('\n'.join(lines))

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('directory',type=Path)
    p.add_argument('pin')
    p.add_argument('output',type=Path)
    p.add_argument('files',type=Path,nargs='+')
    args=p.parse_args()
    report(args.directory,args.pin,args.files,args.output)
