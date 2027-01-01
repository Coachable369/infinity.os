"""Paired historical regression under equal native batches with the full opt-in reader enabled."""
from collections import Counter
from qa19_learn import Runtime,course,hard
from aca_reader import Arbitration
import time
import tempfile
import secrets
import numpy as np
from qa17_eval import profile,Store,RIGHTS,trained,bridge,Discovery
from qa17_ref import frozen,folder,ROOT,save,output,require,read,metrics,seal,instance,load,Reader
from qa14_base import identities
from qa14_extra import extra,evaluate
from nsg_reader import SemanticReader,models
from qa14_battery import questions,checkpoint


# ------------------------=
# FUNC: coverage
# DESC: Archive every routing decision and retain all declined attempts in latency distributions.
# ------------------=
def coverage(out,scope,traces):
    save(out,scope+'-traces',traces)
    summary={k:sum(t[k] for t in traces) for k in ('called','unknown','lexical','lookups','retrieved','cycles')}
    summary.update(reasons=Counter(t['reason'] for t in traces),routes=Counter(t['route'] for t in traces),
        specialists=sum(len(t['specialists']) for t in traces),reviewed=sum(bool(t['specialists']) for t in traces),
        bridges=sum(len(t['bridges']) for t in traces),n=len(traces),votes=sum(bool(t['candidate']) for t in traces),
        latency=np.quantile([t['ns']/1e6 for t in traces],[.5,.95]).tolist())
    require(all(t['reason'] for t in traces))
    save(out,scope+'-usage',summary)
    print(scope,summary,flush=True)


# ------------------------=
# FUNC: gate
# DESC: Check every historical signed margin, M2 accuracy and full pipeline decisions under matched budgets.
# ------------------=
def gate(out):
    lock = read(folder(46105)/'lock.json')
    require(identities()==lock['pins'])
    battery = questions(out)
    rows,human,*_ = battery
    unique = list(dict.fromkeys(human+[q for _,q,_ in rows]))
    require(seal(rows)==lock['history'] and seal(unique)==read(folder(45573)/'lock.json')['questions'])
    panel = read(folder(46105)/'panel.json')
    items,_ = frozen()
    with tempfile.TemporaryDirectory(dir=out) as root:
        db = Store(root,'ard',secrets.token_bytes(32),RIGHTS)
        base = instance()
        try:
            profile(db)
            course(db)
            parent = Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True)
            previous = Discovery(parent,trained(folder(48914)/'projection.bin'),db,composition=bridge(folder(48978)/'bridge.bin'))
            pair=models()
            legacy=Runtime(previous,pair,db)
            reader=Arbitration(previous,pair,db)
            start = metrics()
            values = reader.batch(unique)

            checkpoint(out,'CAG',unique,battery,values,start)
            coverage(out,'history',reader.traces)
            prev = read(folder(58077)/'CAG.json')
            changed = [i for i,(a,b) in enumerate(zip(values,prev['margins'],strict=True)) if a!=b]
            save(out,'drift',dict(indices=changed))
            print('drift',len(changed),flush=True)
            for key,group in panel.items():
                require(seal(group)==lock[key])
                margins = reader.batch([q for _,_,q,_ in group])
                old = read(folder(48407)/('full-'+key+'.json'))
                hits = [int(v*(2*y-1)>0) for v,(*_,y) in zip(margins,group,strict=True)]
                save(out,key,dict(hits=hits,margins=margins))
                print(key,sum(hits),sum(x<y for x,y in zip(hits,old['hits'])),flush=True)
                require(all(a>=b for a,b in zip(hits,old['hits'],strict=True)))
            start = metrics()
            votes = reader.batch([r['prompt'] for r in items])
            end = metrics()
            baseline = read(folder(52701)/'integrated.json')['votes']
            save(out,'integrated',dict(votes=votes,cpu=end[1]-start[1],rss=end[2:]))
            coverage(out,'ard',reader.traces)
            history_calls = reader.invoked
            more=extra()
            now=metrics()
            extra_values=reader.batch([q for _,q,_ in more])
            evaluate(out,'additional',more,extra_values)
            coverage(out,'supplement',reader.traces)
            save(out,'cost',dict(cpu=metrics()[1]-now[1],elapsed=metrics()[0]-now[0]))
            save(out,'vocab',[reader.inspect(q) for _,q,_ in hard()])
            old_extra=read(folder(52672)/'ard.json')['margins']
            save(out,'coverage',dict(history_and_panels=history_calls,extra=reader.invoked-history_calls,
                extra_drift=[i for i,(x,y) in enumerate(zip(extra_values,old_extra,strict=True)) if x!=y],
                ard_drift=[i for i,(x,y) in enumerate(zip(votes,baseline,strict=True)) if x!=y]))
            require(identities()==lock['pins'] and len(values)==6570 and len(extra_values)==3960)
            exact=not changed and votes==baseline and extra_values==old_extra
            # Systematic sample stratified by order. Alternate which reader goes first.
            timing = {'ALI':[],'ACA':[]}
            for j,q in enumerate(unique[::137]):
                arms = [('ALI',legacy),('ACA',reader)]
                for name,engine in (arms[::-1] if j%2 else arms):
                    now = time.perf_counter_ns()
                    v = engine.batch([q])[0]
                    timing[name].append((time.perf_counter_ns()-now)/1e6)
                    require(v==(values if name=='ACA' else prev['margins'])[j*137])
            a,b = [np.quantile(timing[k],[.5,.95]) for k in ('ALI','ACA')]
            save(out,'timing',dict(raw=timing,baseline=a.tolist(),candidate=b.tolist(),ratio=(b/a).tolist()))
            print(a,b,b/a,flush=True)
            new=read(out/'CAG.json')
            perf=dict(correct_per_cpu=sum(new['hits'])/new['cpu'],ratio=prev['cpu']/new['cpu'],
                      matched_batch=new['elapsed'],exact=exact,latency=bool(b[0]<=1.10*a[0] and b[1]<=1.15*a[1]))
            save(out,'performance',perf)
            print(perf)
            require(exact and perf['latency'] and perf['ratio']>=1.2 and new['elapsed']<=6.08)
        finally:
            base.close()
            db.close()


if __name__=='__main__':
    gate(output())
