"""Frozen signed-margin replay and item-level no-loss gate for the CPU pose reader."""
from qa26_history import (ROOT, audit26, checkpoint, extra, evaluate, folder, metrics, models,
                          output, questions, reader, read, require, save, seal, signals, instance,
                          Store, RIGHTS, digest)
from pose_reader import PoseReader, WORKER
import numpy as np
import secrets
import tempfile
import time


# ------------------------=
# FUNC: paired_index
# DESC: Score every selected and rejected option and retain the auxiliary cohort separately.
# ------------------=
def paired_index(tasks,old,new):
    wins=losses=affected=0
    for task,x,y in zip(tasks,old['decisions'],new['decisions'],strict=True):
        if x==y:
            continue
        require(task.section=='R')
        wins+=((x^y)&(x^task.key)).bit_count()
        losses+=((x^y)&(y^task.key)).bit_count()
        affected+=1
    a,b=(v['scores']['total'] for v in (old,new))
    require(a['n']==b['n'] and a['maximum']==b['maximum'] and not b['outside_observed_range'])
    require(b['raw']-a['raw']==wins-losses)
    return dict(wins=wins,losses=losses,items=affected,points=round(b['norm_score']-a['norm_score'],2))


# ------------------------=
# FUNC: replay
# DESC: Require original margins prior to review, exact nonvisual retention and matched performance.
# ------------------=
def replay(out,r):
    ref=folder(75899)
    battery=questions(out)
    rows,human,tasks,*_=battery
    unique=list(dict.fromkeys(human+[q for _,q,_ in rows]))
    require(len(unique)==6570 and seal(unique)==read(folder(45573)/'lock.json')['questions'])
    require(seal(rows)==read(folder(46105)/'lock.json')['history'])
    start=metrics()
    values=r.batch(unique)
    checkpoint(out,'CAG',unique,battery,values,start)
    signals(out,'history',r)
    a,b=[read(p/'CAG.json') for p in (ref,out)]
    report=paired_index(tasks,a['human'],b['human'])
    require(a['hits']==b['hits'] and a['scores']==b['scores'])
    changed=0
    for x,y,t in zip(a['margins'],values,r.traces,strict=True):
        if 'pose' in t:
            require(t['prior']==x and t['final']==y)
        if x!=y:
            require(t['pose']['views']==4 and t['changed'] and x*y<0)
            changed+=1
    require(changed==report['wins']+report['losses'])
    report.update(seconds=b['elapsed'],cpu=b['cpu'],rate=sum(b['hits'])/b['cpu'],rss=b['rss'])
    print(report,flush=True)
    more=extra()
    require(len(more)==3960)
    margins=r.batch([q for _,q,_ in more])
    evaluate(out,'additional',more,margins)
    signals(out,'supplement',r)
    require(read(out/'additional.json')==read(ref/'additional.json'))
    latencies=[]
    for i in range(0,len(unique),137):
        s=time.perf_counter()
        value=r.batch([unique[i]])[0]
        latencies.append(1000*(time.perf_counter()-s))
        require(value==values[i])
    median,p95=np.quantile(latencies,[.5,.95]).tolist()
    report.update(median=median,p95=p95,worker=digest(WORKER),
        performance=report['rate']>=659 and b['elapsed']<=6.08 and median<=303 and p95<=330,
        gain=report['points']>=5 and report['losses']==0)
    save(out,'regression',dict(report=report,latencies=latencies))
    print(report,flush=True)
    require(report['gain'] and report['performance'])


if __name__=='__main__':
    out=output()
    pins=audit26()
    save(out,'before',pins)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            replay(out,PoseReader(reader(db,base).parent,models(),db))
        finally:
            base.close()
            db.close()
            after=audit26()
            save(out,'after',after)
            require(after==pins)
