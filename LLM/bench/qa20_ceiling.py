"""Diagnostic only. Force every branch off-policy to measure opportunity lost to early exits."""
from qa20_base import *
from aca_reader import Arbitration
from aca_graph import Branches,Language,SOURCES,choose,separate

# ------------------------=
# FUNC: ceiling
# DESC: Keep optional alternative generation distinct from the predeclared control arms.
# ------------------=
def ceiling(out,base,db):
    cfg,rows=panel20()
    profile(db)
    course(db)
    pair=models()
    parent=previous(base)
    r=Arbitration(parent,pair,db)
    for tag,items in [('novel',rows),('retained',panel19()['rows']),('integrated',locked())]:
        lines=[row['prompt'] for row in items]
        start=metrics()
        margins=r.batch(lines)
        cost=metrics()[1]-start[1]
        decisions=r.traces
        options=[]
        for q,y,t,row in zip(lines,margins,decisions,items,strict=True):
            signed=2*row['label']-1
            graphs=r.pool.candidates(q,budget=5)
            index,votes,reason=r.policy.rank(graphs)
            proposed={c.source:choose(*separate(q),c.result) if c.viable else 0 for c in graphs}
            value=proposed[graphs[index].source] if index is not None else 0
            valid=[k for k,x in proposed.items() if x*signed>0]
            disagreement=any(x>0 for x in proposed.values()) and any(x<0 for x in proposed.values())
            options.append(dict(prior=t['prior'],actual=y,proposed=proposed,alternatives=valid,
                forced=value,conflict=disagreement,correct=y*signed>0,forced_correct=value*signed>0,
                committed=bool(t['prior']),oracle=bool(valid or t['prior']*signed>0)))
        stats=dict(n=len(items),batch_cpu=cost,choices={s:sum(s in v['alternatives'] for v in options) for s in SOURCES},
               disagreement=sum(v['conflict'] for v in options),correct=sum(v['correct'] for v in options),
               conflict_right=sum(v['correct'] and v['conflict'] for v in options),
               oracle=sum(v['oracle'] for v in options),forced=sum(v['forced_correct'] for v in options),
               missed_committed=sum(v['oracle'] and not v['correct'] and v['committed'] for v in options),
               missed_active=sum(v['oracle'] and not v['correct'] and not v['committed'] for v in options))
        print(tag,stats,flush=True)
        save(out,tag,dict(stats=stats,items=options))
    require(identities()==cfg['pins'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            ceiling(out,base,db)
        finally:
            db.close()
            base.close()
