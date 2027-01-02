"""Assess confidence tails exclusively on the original R0029 training calibration fold."""
import time
import math
from qa29_train import table,normalized,examples,output,save,require
from qa30_eval import Entailment,folder,LANGUAGE


# ------------------------=
# FUNC: calibrate
# DESC: Estimate conservative one-sided cutoffs with zero in-fold mistakes and minimum support.
# ------------------=
def calibrate(out):
    start=time.process_time()
    blocked=set()
    for split in ('snli-validation','rte','piqa','ecare-validation','copa'):
        field='goal' if split=='piqa' else 'premise'
        blocked.update(map(normalized,table(split)[field].to_pylist()))
    fit,dev=set(),set()
    require(sum(1 for _ in examples(120000,blocked,fit))==120000)
    model=Entailment(folder(84835)/'language.bin',LANGUAGE)
    rows=[]
    for ix,y in examples(4000,blocked|fit,dev,True):
        z=float(model.weights[ix].sum())/model.temperature
        rows.append((1/(1+math.exp(-max(-30.,min(30.,z)))),y))
    require(len(rows)==len(dev)==4000 and dev.isdisjoint(fit|blocked))
    result={}
    for sign in [0,1]:
        scores=[(x if sign else 1-x,y==sign) for x,y in rows]
        edge=max(x for x,good in scores if not good)
        accepted=sum(x>edge for x,_ in scores)
        result[str(sign)]=dict(cutoff=edge if accepted>=30 else None,support=accepted,edge=edge)
    result.update(cpu=time.process_time()-start,n=len(rows),model=LANGUAGE)
    save(out,'calibration',result)
    print(result)


if __name__=='__main__':
    calibrate(output())
