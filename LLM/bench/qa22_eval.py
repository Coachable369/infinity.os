"""Score frozen paired predictions, with all diagnostic oracles confined to this evaluator."""
from archive_paths import run_file
from qa21_freeze import *
from qa19_learn import teach
from qa14_statistics import wilson,delta,holm
from qa17_ref import paths,probe,BIN
from qa22_fit import curriculum
from amhr_reader import Reflection
from amhr_memory import proposal
from ali_reader import Runtime
PIN22='4db0cb7282234807e29a603c339640f2b18a2d55279ce8c1e5cb7399c3a7d889'

# ------------------------=
# FUNC: locked22
# DESC: Verify exact input bytes, identities and test ordering in advance of scoring.
# ------------------=
def locked22():
    path=folder(65162)
    require(digest(path/'lock.json')==PIN22)
    tag=read(path/'lock.json')
    rows=read(path/'rows.json')
    lines=[q for _,q,_ in rows]+[flip(q) for _,q,_ in rows]
    require(identities()==tag['pins'] and seal(rows)==tag['rows'] and seal(lines)==tag['tests'])
    return rows,lines,tag

# ------------------------=
# FUNC: measure
# DESC: Count choice invariance without rewarding abstentions or hits on the other orientation.
# ------------------=
def measure(v,rows):
    n=len(rows)
    require(len(v)==n*2)
    out={}
    for name,start,end in [('history',0,144),('transfer',144,n)]:
        x=[int(v[i]*(2*rows[i][2]-1)>0) for i in range(start,end)]
        y=[int(v[i+n]*(2*rows[i][2]-1)<0) for i in range(start,end)]
        both=[a*b for a,b in zip(x,y)]
        out[name]=dict(total=end-start,hits=x,correct=sum(x),reverse=sum(y),both=sum(both),
          robust=both,ci=wilson(sum(x),len(x)),abstain=sum(not k for k in v[start:end]),
          groups={g:sum(h for h,r in zip(x,rows[start:end]) if r[0]==g) for g,_,_ in rows[start:end]})
    return out

# ------------------------=
# FUNC: confidence
# DESC: Compute absolute calibration error, reliability, Brier loss and coverage for scored decisions.
# ------------------=
def confidence(points):
    if not points:
        return {}
    bins=[]
    for j in range(10):
        part=[(p,h) for p,h in points if min(9,int(p*10))==j]
        if part:
            bins.append([len(part),sum(p for p,h in part)/len(part),sum(h for p,h in part)/len(part)])
    return dict(n=len(points),brier=sum((p-h)**2 for p,h in points)/len(points),
        ece=sum(k*abs(a-b) for k,a,b in bins)/len(points),curve=bins,
        wrong_high=sum(p>=.9 and not h for p,h in points),
        coverage=[[t,sum(p>=t for p,h in points),sum(p>=t and h for p,h in points)] for t in (0,.5,.75,.9,.95)])

# ------------------------=
# FUNC: policy_curve
# DESC: Fit only externally validated operator traces and rescore a disjoint panel across revisions.
# ------------------=
def policy_curve(out,parent,pair,lines,rows):
    from pathlib import Path
    with tempfile.TemporaryDirectory(dir=out) as root:
        db=Store(root,'bench',secrets.token_bytes(32),RIGHTS)
        try:
            k=secrets.token_bytes(32)
            dev=Reflection(parent,pair)
            pool=[]
            for stem,y in curriculum(41894,16):
                p,f,t=dev.derive(stem)
                if t.get('reconsidered'):
                    pool.append((t,f.value==y and y is not None and t['initial']!=y))
            require(pool and any(win for _,win in pool) and not all(win for _,win in pool))
            curve={}
            prev=0
            for n in (0,10,100,1000,10000):
                s=metrics()
                if n:
                    events=[proposal(*pool[i%len(pool)],'proof'+str(i)) for i in range(prev,n)]
                    teach(db,k,events)
                cost=metrics()[1]-s[1]
                prev=n
                reader=Reflection(parent,pair,db)
                start=metrics()
                values=reader.batch(lines)
                result=measure(values,rows)
                ts=[t['amhr'] for t in reader.traces]
                curve[n]=dict(cpu=metrics()[1]-start[1],train=cost,hits=sum(x['correct'] for x in result.values()),
                    transfer=result['transfer']['both'],records=len(db.snapshot()[2]),pool=len(pool),
                    credits=sum(bool(t.get('credit')) for t in ts),steps=sum(t.get('steps',0) for t in ts),
                    bytes=sum(p.stat().st_size for p in Path(root).iterdir() if p.is_file()))
                save(out,'curve'+str(n),dict(summary=curve[n],values=values))
                print(n,curve[n],flush=True)
            save(out,'curve',curve)
        finally:
            db.close()

# ------------------------=
# FUNC: execute
# DESC: Measure each intervention through a complete reader call on the identical paired inputs.
# ------------------=
def execute(out):
    rows,lines,lock=locked22()
    hermes=read(folder(65162)/'Hermes.json')
    results={'Hermes':measure(hermes['margins'],rows)}
    spec=read()['versions']['0.11.0']
    bank,m=paths(spec)
    start=metrics()
    native_vals=probe([BIN/'assess',run_file(m),bank/'core.bin',spec['bank']],'binary',lines,1)
    save(out,'native',dict(values=native_vals,cpu=metrics()[1]-start[1]))
    results['native']=measure(native_vals,rows)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            aca=reader(db,base)
            parent=aca.parent
            pair=models()
            arms={'ACA':aca,'vocab':Runtime(parent,pair,db,binding=False),'aca_confidence':Arbitration(parent,pair,db,mode='confidence')}
            for mode in ('rule','fixed','forced','random','confidence','detection','no_memory','adaptive'):
                arms[mode]=Reflection(parent,pair,db,strategy=mode)
            for mode,r in arms.items():
                start=metrics()
                vals=r.batch(lines)
                end=metrics()
                results[mode]=res=measure(vals,rows)
                meta=dict(cpu=end[1]-start[1],elapsed=end[0]-start[0],rss=end[2:],values=vals,
                          experts=sum(len(t['specialists']) for t in r.traces),cycles=sum(t['cycles'] for t in r.traces),
                          steps=sum(t.get('amhr',{}).get('steps',0) for t in r.traces))
                save(out,mode,meta)
                print(mode,[(a['correct'],a['both']) for a in res.values()],meta['cpu'],flush=True)
                if mode=='adaptive':
                    save(out,'traces',r.traces)
            effects={}
            for name in ['rule','forced','fixed','random','confidence','ACA','Hermes','vocab']:
                effects[name]=delta(results['adaptive']['transfer']['robust'],results[name]['transfer']['robust'],10)
            summary=dict(arms=results,paired=holm(effects))
            traces=arms['adaptive'].traces
            for key,first,last in [('history',0,144),('transfer',144,264)]:
                old=results['ACA'][key]['hits']
                new=results['adaptive'][key]['hits']
                ts=[t['amhr'] for t in traces[first:last]]
                candidates=['rule','fixed','forced','random','confidence','detection','ACA','vocab','adaptive']
                ceil=[max(results[m][key]['hits'][i] for m in candidates) for i in range(len(new))]
                detected=[int(bool(t.get('issues')) or not t.get('verified')) for t in ts]
                tp=sum(d and not h for d,h in zip(detected,old))
                summary[key]=dict(gains=sum(x>y for x,y in zip(new,old)),losses=sum(x<y for x,y in zip(new,old)),
                    verified=sum(bool(t.get('verified')) for t in ts),oracle=sum(ceil),
                    correct_rescuable=sum(x>y for x,y in zip(ceil,old)),
                    reversals=sum(bool(t.get('backtracked')) for t in ts),
                    alarms=sum(detected),detection_f1=2*tp/max(1,sum(detected)+len(old)-sum(old)),
                    confidence=confidence([(t['confidence_after'],h) for t,h in zip(ts,new) if t.get('verified')]),
                    correct_retained=sum(x*y for x,y in zip(new,old)))
            save(out,'summary',summary)
            print({k:[(a['correct'],a['both']) for a in results[k].values()] for k in ('Hermes','native')})
            policy_curve(out,parent,pair,lines,rows)
            require(identities()==lock['pins'])
        finally:
            base.close()
            db.close()

if __name__=='__main__':
    execute(output())
