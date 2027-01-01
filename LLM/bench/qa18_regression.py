"""Paired historical regression under equal native batches with the full opt-in reader enabled."""
from pathlib import Path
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
            parent = Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True)
            previous = Discovery(parent,trained(folder(48914)/'projection.bin'),db,composition=bridge(folder(48978)/'bridge.bin'))
            reader = SemanticReader(previous,models(),db)
            start = metrics()
            values = reader.batch(unique)
            save(out,"usage",dict(invocations=reader.invoked))
            checkpoint(out,'CAG',unique,battery,values,start)
            prev = read(folder(52701)/'CAG.json')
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
            history_calls = reader.invoked
            more=extra()
            extra_values=reader.batch([q for _,q,_ in more])
            evaluate(out,'additional',more,extra_values)
            old_extra=read(folder(52672)/'ard.json')['margins']
            save(out,'coverage',dict(history_and_panels=history_calls,extra=reader.invoked-history_calls,
                extra_drift=[i for i,(x,y) in enumerate(zip(extra_values,old_extra,strict=True)) if x!=y],
                ard_drift=[i for i,(x,y) in enumerate(zip(votes,baseline,strict=True)) if x!=y]))
            require(identities()==lock['pins'] and len(values)==6570 and len(extra_values)==3960)
            require(not changed and votes==baseline and extra_values==old_extra)
            # Systematic sample stratified by order. Alternate which reader goes first.
            timing = {'parent':[],'nsg':[]}
            for j,q in enumerate(unique[::137]):
                arms = [('parent',previous),('nsg',reader)]
                for name,engine in (arms[::-1] if j%2 else arms):
                    now = time.perf_counter_ns()
                    v = engine.batch([q])[0]
                    timing[name].append((time.perf_counter_ns()-now)/1e6)
                    require(v==values[j*137])
            a,b = [np.quantile(timing[k],[.5,.95]) for k in ('parent','nsg')]
            save(out,'timing',dict(raw=timing,baseline=a.tolist(),candidate=b.tolist(),ratio=(b/a).tolist()))
            print(a,b,b/a,flush=True)
            require(b[0]<=1.15*a[0] and b[1]<=1.20*a[1])
        finally:
            base.close()
            db.close()


if __name__=='__main__':
    gate(output())
