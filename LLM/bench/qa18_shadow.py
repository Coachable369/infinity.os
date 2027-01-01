"""Measure broader routing costs without changing the primary experimental reader or its predictions."""
from collections import Counter
import time
import numpy as np
from qa18_base import *
from nsg_reader import SemanticReader,models
from qa14_battery import questions

# ------------------------=
# FUNC: replay
# DESC: Attribute disagreements after inference. Never pass the answer to a reader.
# ------------------=
def replay(out):
    rows,human,*_=questions(out)
    unique=list(dict.fromkeys(human+[q for _,q,_ in rows]))
    require(seal(unique)==read(folder(45573)/'lock.json')['questions'])
    base=instance()
    try:
        parent=previous(base)
        nsg=SemanticReader(parent,models())
        margins=read(folder(54239)/'CAG.json')['margins']
        keyed={q:(g,2*y-1) for g,q,y in rows}
        interventions=[]
        outcomes=Counter()
        t=metrics()
        for i,(q,y) in enumerate(zip(unique,margins,strict=True)):
            d,v,vote=nsg.examine(q)
            if vote:
                group,sign=keyed.get(q,('norm-only',0))
                outcomes['opposed' if vote*y<0 else 'agreed' if y else 'new']+=1
                outcomes['right' if vote*sign>0 else 'wrong' if sign else 'unscored']+=1
                interventions.append([i,group,y,vote,sign,v.state])
        elapsed=metrics()[1]-t[1]
        times={'prior':[],'broad':[]}
        for j,q in enumerate(unique[::137]):
            for mode in (list(times)[::(-1 if j%2 else 1)]):
                start=time.perf_counter_ns()
                if mode=='broad':
                    nsg.examine(q)
                answer=parent.batch([q])[0]
                times[mode].append((time.perf_counter_ns()-start)/1e6)
                require(answer==margins[j*137])
        report={k:np.quantile(values,[.5,.95]).tolist() for k,values in times.items()}
        save(out,'shadow',dict(cpu=elapsed,summary=outcomes,decisions=interventions,quantiles=report,ms=times))
        print(outcomes,report,[r for r in interventions if r[2]*r[3]<0])
        require(identities()==read(folder(52918)/'lock.json')['pins'])
    finally:
        base.close()

if __name__=='__main__':
    replay(output())
