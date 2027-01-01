"""Secondary attribution only. Do not train on, select on or replace the frozen primary with this analysis."""
import time
from collections import Counter
import numpy as np
from qa18_base import *
from qa18_eval import counts
from nsg import models,tokens,torch,pack
from nsg_reader import SemanticReader
from ard_reason import separate
from qa14_battery import questions
from qa14_extra import extra

# ------------------------=
# FUNC: audit
# DESC: Isolate the entity tag head and estimate the cost of scoring before fallback on historical inputs.
# ------------------=
def audit(out):
    rows=locked()
    pair=models()
    raw=[]
    matched=[]
    full=read(folder(53523)/'full-details.json')
    for r,result in zip(rows,full,strict=True):
        found=set()
        for turn in r['turns']:
            for sentence in re.split(r'[.!?;]',turn):
                ws=tokens(sentence)
                if not ws:
                    continue
                with torch.inference_mode():
                    ids=pair[0].tags(pair[0](pack([ws])))[0].argmax(-1).tolist()
                found.update(t.lower() for t,k in zip(ws,ids) if k==1)
        raw.append(counts(found,set(r['entities'])))
        matched.append(int(result['query']==r['query']))
    battery=questions(out)
    old,human,*_=battery
    unique=list(dict.fromkeys(human+[q for _,q,_ in old]))
    require(seal(unique)==read(folder(45573)/'lock.json')['questions'])
    # Force the unmodified interpreter upstream for cost and coverage, never override a release margin.
    base=instance()
    try:
        r=SemanticReader(previous(base),pair)
        report={}
        for name,texts,key in [('history',unique,'CAG'),('supplement',[q for g,q,y in extra()],'additional')]:
            margins=read(folder(54239)/(key+'.json'))['margins']
            outcomes=Counter()
            start=time.process_time()
            lat=[]
            errors=Counter()
            for q,y in zip(texts,margins,strict=True):
                outcomes['polar']+=int(set(separate(q)[1])=={'yes','no'})
                tick=time.perf_counter_ns()
                try:
                    _,v,vote=r.examine(q)
                except ValueError as exc:
                    errors[str(exc)]+=1
                    outcomes['refused']+=1
                    continue
                finally:
                    lat.append((time.perf_counter_ns()-tick)/1e6)
                outcomes['reviewed']+=int(bool(v.stats.get('specialists')))
                outcomes[v.state]+=1
                outcomes['answers']+=int(vote!=0)
                outcomes['opposition']+=int(vote*y<0)
            report[name]=dict(outcomes=outcomes,cpu=time.process_time()-start,errors=errors,n=len(lat),ms=np.quantile(lat,[.5,.95]).tolist())
    finally:
        base.close()
    a,b,c=map(int,np.sum(raw,axis=0))
    require(identities()==read(folder(52918)/'lock.json')['pins'])
    results=dict(pure_tag=[a,b,c,2*a/(b+c)],query=sum(matched),shadow=report)
    save(out,'attribution',results)
    print(results)

if __name__=='__main__':
    audit(output())
