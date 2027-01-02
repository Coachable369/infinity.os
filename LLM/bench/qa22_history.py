"""R0022 regression. Retain every scored margin and reject individual losses."""
from archive_paths import run_file
from qa21_freeze import *
from qa20_regression import questions,checkpoint,coverage,extra,evaluate,frozen
from qa18_eval import evaluate as dialogue
from qa17_ref import score,paths
from qa22_eval import Reflection,locked22
import time,numpy as np

# ------------------------=
# FUNC: changes
# DESC: Compare individual scored decisions in original order.
# ------------------=
def changes(a,b):
    pairs=list(zip(a,b,strict=True))
    return dict(n=len(pairs),before=sum(a),after=sum(b),wins=sum(x<y for x,y in pairs),
                losses=[i for i,(x,y) in enumerate(pairs) if x>y])

# ------------------------=
# FUNC: signals
# DESC: Archive all parent and new decisions and count actual intervention.
# ------------------=
def signals(out,scope,engine):
    coverage(out,scope,engine.traces)
    ts=[t['amhr'] for t in engine.traces]
    return dict(reason=Counter(t['reason'] for t in ts),plans=Counter(t['op'] for t in ts if 'op' in t),
        retried=sum(bool(t.get('reconsidered')) for t in ts),changed=sum(bool(t.get('changed')) for t in ts),
        symbols=sum(bool(t.get('symbols')) for t in ts),review=sum(bool(t.get('specialists')) for t in ts),
        experts=sum(len(t.get('specialists',())) for t in ts),cycles=sum(t.get('cycles',0) for t in ts),
        reused=sum(bool(t.get('review_reused')) for t in ts),work_ms=sum(t.get('ns',0) for t in ts)/1e6)

# ------------------------=
# FUNC: run22
# DESC: Reuse frozen scorers, before and after hashes, timing sample and conversation suite.
# ------------------=
def run22(out,engine):
    lock=read(folder(46105)/'lock.json')
    battery=questions(out)
    rows,human,*_=battery
    unique=list(dict.fromkeys(human+[q for _,q,_ in rows]))
    require(seal(rows)==lock['history'] and seal(unique)==read(folder(45573)/'lock.json')['questions'])
    require(len(unique)==6570 and len(rows)==6064)
    stats={}
    timing={}
    usage={}
    start=metrics()
    values=engine.batch(unique)
    checkpoint(out,'CAG',unique,battery,values,start)
    usage['history']=signals(out,'history',engine)
    old,new=[read(path/'CAG.json') for path in (folder(65351),out)]
    stats['history']=changes(old['hits'],new['hits'])
    margin_changes=[i for i,(a,b) in enumerate(zip(old['margins'],values,strict=True)) if a!=b]
    require(all(engine.traces[i]['amhr'].get('changed') for i in margin_changes))
    timing.update(cpu=new['cpu'],elapsed=new['elapsed'],rss=new['rss'],rate=sum(new['hits'])/new['cpu'])
    print('history',stats,timing,len(margin_changes),flush=True)
    more=extra()
    require(len(more)==3960)
    start=metrics()
    vals=engine.batch([q for _,q,_ in more])
    timing['supplement']=metrics()[0]-start[0]
    evaluate(out,'additional',more,vals)
    usage['supplement']=signals(out,'supplement',engine)
    a,b=[read(path/'additional.json') for path in (folder(65351),out)]
    stats['supplement']=changes(a['hits'],b['hits'])
    stats['supplement']['changed']=sum(x!=y for x,y in zip(a['margins'],vals,strict=True))
    for key,group in read(folder(46105)/'panel.json').items():
        require(seal(group)==lock[key])
        margins=engine.batch([q for _,_,q,_ in group])
        hits=[int(v*(2*y-1)>0) for v,(*_,y) in zip(margins,group,strict=True)]
        stats[key]=changes(read(folder(65351)/(key+'.json'))['hits'],hits)
        save(out,key,dict(hits=hits,margins=margins))
    items,_=frozen()
    votes=engine.batch([r['prompt'] for r in items])
    baseline=read(folder(65351)/'integrated.json')['votes']
    before,after=[[int(v*(2*r['label']-1)>0) for r,v in zip(items,vs,strict=True)] for vs in (baseline,votes)]
    stats['ARD']=changes(before,after)
    save(out,'discovery',dict(votes=votes))
    for key,group,ref in [('ACA',panel20()[1],58964),('retained',panel19()['rows'],58068),('integrated',locked(),52929)]:
        prev=read(folder(58999)/(key+'.json'))
        hermes=read(folder(ref)/'Hermes.json')
        require(hermes['items']==prev['items']==seal(group))
        start=metrics()
        score(out,key,group,engine.batch([r['prompt'] for r in group]),start)
        stats[key]=changes(prev['hits'],read(out/(key+'.json'))['hits'])
        stats[key]['Hermes']=sum(hermes['hits'])
    results=dialogue(engine,locked())
    save(out,'detail',results)
    m={k:np.sum([x[k] for x in results],axis=0).tolist() for k in ('entities','roles','relations')}
    m['references']=sum(row['references'] for row in results)
    m['direct']={g:sum(x['vote']*(2*y['label']-1)>0 for x,y in zip(results,locked()) if y['group']==g)
                 for g in sorted({y['group'] for y in locked()})}
    save(out,'metrics',m)
    print(stats,m,flush=True)
    samples=[]
    for i in range(0,len(unique),137):
        s=time.perf_counter_ns()
        vote=engine.batch([unique[i]])[0]
        samples.append((time.perf_counter_ns()-s)/1e6)
        require(vote==values[i])
    p50,p95=np.quantile(samples,[.5,.95]).tolist()
    timing.update(raw=samples,median=p50,p95=p95)
    save(out,'regression',dict(scores=stats,usage=usage,changed=margin_changes,timing=timing,
        perf_gate=timing['rate']>=659 and timing['elapsed']<=6.08 and p50<=303 and p95<=330,
        same_index=old['human']==new['human'],same_details=m==read(folder(58999)/'metrics.json')))
    print('latency',p50,p95,flush=True)
    require(old['human']==new['human'] and m==read(folder(58999)/'metrics.json'))
    require(all(not group['losses'] for group in stats.values()))

# ------------------------=
# FUNC: audit22
# DESC: Recheck registered bank and transformer bytes, protected executables and input seals.
# ------------------=
def audit22():
    entries=read()['versions']
    for item in entries.values():
        bank,model=paths(item)
        require(digest(bank/'core.bin')==item['bank'] and digest(run_file(model))==item['model'])
    pins=identities()
    require(len(entries)==11 and len(pins)==48)
    return dict(versions=len(entries),protected=pins,snapshot=snapshot())

if __name__=='__main__':
    out=output()
    locked22()
    pins=audit22()
    save(out,'before',pins)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            run22(out,Reflection(reader(db,base).parent,models(),db))
        finally:
            base.close()
            db.close()
            after=audit22()
            save(out,'after',after)
            require(pins==after)
