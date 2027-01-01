"""Paired historical regression under equal native batches with the full opt-in reader enabled."""
from pathlib import Path
import time
import tempfile
import secrets
import numpy as np
from qa17_eval import profile,Store,RIGHTS,trained,bridge,Discovery
from qa17_ref import frozen,folder,ROOT,save,output,require,read,metrics,seal,instance,load,Reader
from qa14_base import identities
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
            reader = Discovery(parent,trained(folder(48914)/'projection.bin'),db,composition=bridge(folder(48978)/'bridge.bin'))
            start = metrics()
            values = reader.batch(unique)
            checkpoint(out,'CAG',unique,battery,values,start)
            prev = read(folder(48407)/'CAG.json')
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
            require(votes==read(folder(49038)/'arms.json')['full']['values'])
            save(out,'integrated',dict(votes=votes,cpu=end[1]-start[1],rss=end[2:]))
            require(not changed)
            # Systematic sample stratified by order. Alternate which reader goes first.
            timing = {'parent':[],'ard':[]}
            for j,q in enumerate(unique[::137]):
                arms = [('parent',parent),('ard',reader)]
                for name,engine in (arms[::-1] if j%2 else arms):
                    now = time.perf_counter_ns()
                    v = engine.batch([q])[0]
                    timing[name].append((time.perf_counter_ns()-now)/1e6)
                    require(v==values[j*137])
            a,b = [np.quantile(timing[k],[.5,.95]) for k in ('parent','ard')]
            save(out,'timing',dict(raw=timing,baseline=a.tolist(),candidate=b.tolist(),ratio=(b/a).tolist()))
            print(a,b,b/a,flush=True)
            require(b[0]<=1.15*a[0] and b[1]<=1.20*a[1])
        finally:
            base.close()
            db.close()


if __name__=='__main__':
    gate(output())
