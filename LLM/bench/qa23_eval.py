"""Paired interventions and previous-reader no-loss checks. Do not export data to runtime."""
from qa22_history import *
from qa22_eval import confidence,delta,holm,wilson,measure
from qa21_tasks import recode
from amhr_prose import Reconsider
from amhr_binding import PIN

LOCK='04a311868f5c84e788322a0866de31b6d8a3897199bf0b18ecc9684313f7f9a6'

# ------------------------=
# FUNC: paired
# DESC: Require both orders separately and expose each loss regardless of aggregate gain.
# ------------------=
def paired(rows,values):
    n=len(rows)
    require(len(values)==2*n)
    hits=[int(v*(2*y-1)>0) for v,(_,_,y) in zip(values[:n],rows,strict=True)]
    inv=[int(v*(2*y-1)<0) for v,(_,_,y) in zip(values[n:],rows,strict=True)]
    return dict(hits=hits,correct=sum(hits),reverse=sum(inv),both=sum(x*y for x,y in zip(hits,inv)),ci=wilson(sum(hits),n))

# ------------------------=
# FUNC: evaluate23
# DESC: Compare identical prose, typed, stress and counterfactual inputs through the actual reader.
# ------------------=
def evaluate23(out,base,db):
    src=folder(67379)
    require(digest(src/'lock.json')==LOCK)
    lock=read(src/'lock.json')
    require(lock['pins']==audit22())
    require(all(digest(ROOT/k)==v for k,v in lock['source'].items()))
    rows=read(src/'rows.json')
    lines=[q for _,q,_ in rows]+[flip(q) for _,q,_ in rows]
    require(seal(rows)==lock['rows'] and seal(lines)==lock['inputs'])
    arms={'Hermes':paired(rows,read(src/'Hermes.json')['values'])}
    for name in ('adaptive','rule','confidence','fixed','forced'):
        arms['previous_'+name]=paired(rows,read(src/(name+'.json')))
    parent=reader(db,base).parent
    pair=models()
    for mode in ('literal','overlap','fixed','learned'):
        r=Reconsider(parent,pair,db,interpreter=mode)
        start=metrics()
        values=r.batch(lines)
        end=metrics()
        ts=[t['revision'] for t in r.traces]
        require(all(a.get('claim')==b.get('claim') for a,b in zip(ts[:128],ts[128:],strict=True)))
        save(out,mode,dict(values=values,traces=ts))
        stats=paired(rows,values)
        stats.update(cpu=end[1]-start[1],elapsed=end[0]-start[0],changes=changes(arms['previous_adaptive']['hits'],stats['hits']),
            calibration=confidence([(t['claim']['score'],h) for t,h in zip(ts[:128],stats['hits']) if 'claim' in t]))
        arms[mode]=stats
    effects=holm({k:delta(arms['learned']['hits'],v['hits'],8) for k,v in arms.items() if k!='learned'})
    print('prose',{k:(v['correct'],v['both']) for k,v in arms.items()},flush=True)
    save(out,'prose',dict(arms=arms,effects=effects,pin=PIN))
    samples,queries,_=locked22()
    values=r.batch(queries)
    require(values==read(folder(66741)/'adaptive.json')['values'])
    typed=measure(values,samples)
    ts=r.traces
    flags={}
    for tag,a,b in [('history',0,144),('transfer',144,264)]:
        targets=read(folder(66741)/'summary.json')['arms']['ACA'][tag]['hits']
        for key in ('early','verified'):
            found=[bool(t['amhr'].get('issues')) or not t['amhr'].get('verified') if key=='early'
                   else t['revision']['parent_unverified'] for t in ts[a:b]]
            tp=sum(d and not y for d,y in zip(found,targets))
            flags[tag+'_'+key]=dict(alarms=sum(found),tp=tp,
                f1=2*tp/(sum(found)+len(targets)-sum(targets)))
    stripped=[q.split(' A) ')[0]+' A) missing B) unknown Answer A or B.' for _,q,_ in samples]
    require(not any(r.batch(stripped)))
    for old,t in zip(ts[:264],r.traces,strict=True):
        require(all(t['amhr'].get(k)==old['amhr'].get(k) for k in ('goal','hypotheses','proof','result')))
    stress=[(g,recode(q),y) for g,q,y in samples[:144]]
    values=r.batch([q for _,q,_ in stress]+[flip(q) for _,q,_ in stress])
    raw=paired(stress,values)
    prev=paired(stress,read(folder(66742)/'paraphrases.json')['values'])
    raw['changes']=changes(prev['hits'],raw['hits'])
    save(out,'diagnostic',dict(typed=typed,alarms=flags,recode=raw,values=values))
    print('recode',raw['changes'],raw['both'],'alarms',flags,flush=True)
    require(not raw['changes']['losses'] and not arms['learned']['changes']['losses'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            evaluate23(out,base,db)
        finally:
            db.close()
            base.close()
