"""Sensitivity of the secondary hard forms to human item-selection splits."""
from math import ceil
from statistics import NormalDist
from pathlib import Path
import sys
import numpy as np
from qa29_difficulty import (panel,observations,split,score,band,empirical,RESULTS,fingerprint,evaluate,
                             read,save,digest,require,output)


# ------------------------=
# FUNC: contribution
# DESC: Retain the original signed scoring for each item and its original units.
# ------------------=
def contribution(task,choice):
    if task.section=='pairs':
        return 100 if choice==task.key else 0 if choice is None else -35
    return 2*(choice&task.key).bit_count()-choice.bit_count()


# ------------------------=
# FUNC: resolution
# DESC: Compute the best-case reference count even if all respondents score strictly below.
# ------------------=
def resolution(target):
    p=NormalDist(100,15).cdf(target)
    n=ceil(NormalDist().inv_cdf(.975)**2*p/(1-p))
    require(band(n,n,0)[0]>=p and band(n-1,n-1,0)[0]<p)
    return n


# ------------------------=
# FUNC: sensitivity
# DESC: Repeat disjoint splits within each cohort and retain the dependence between runs.
# ------------------=
def sensitivity(out,history):
    tasks,norms=panel()
    study,words=observations()
    path=RESULTS/'hermes.json'
    require(digest(path)=='bbfd8f84ab493aa975032aaf460621da4bc1250e85cf8233e248d2ebbaa81751')
    archive=read(path)
    require(archive['sha256']==fingerprint([p for task in tasks for p in task.prompts]))
    ariaes=read(history/'CAG.json')['human']
    require(score(tasks,norms,ariaes['decisions'])==ariaes['scores'])
    hermes=evaluate(tasks,norms,[a-b for a,b in archive['logits']])
    require(len(tasks)==61 and sum(t.section!='pairs' for t in tasks)==17)
    summary=dict(best_case_n=resolution(165),history=digest(history/'CAG.json'),hermes=digest(path))
    for name,start,group,data,hist,counts in [
        ('reasoning',0,tasks[:17],study,norms['total'],dict(V=3,R=3,M=3)),
        ('vocabulary',17,tasks[17:],words,norms['pairs'],dict(pairs=22))]:
        rows=[]
        for seed in range(310700,310764):
            form=split(group,data,hist,counts,seed)
            hard=form['hard']
            require(hard['fraction']<form['remainder']['fraction'])
            record=dict(seed=seed,items=sorted(hard['indices']),difficulty=hard['fraction'])
            for label,model in [('ariaes',ariaes),('hermes',hermes)]:
                total=sum(contribution(group[j],model['decisions'][start+j]) for j in record['items'])
                record[label]=empirical(hard['hist'],total,hard['maximum'])
            rows.append(record)
        item_sets=len({tuple(r['items']) for r in rows})
        result=dict(distinct=item_sets,n=form['n'],wins=sum(r['ariaes']['raw']>r['hermes']['raw'] for r in rows),
                    ties=sum(r['ariaes']['raw']==r['hermes']['raw'] for r in rows))
        for label in ('ariaes','hermes'):
            result[label]=np.quantile([r[label]['percentile'] for r in rows],[0,.05,.50,.95,1]).tolist()
        summary[name]=result
        save(out,name,rows)
    save(out,'sensitivity',summary)
    print(summary)


if __name__=='__main__':
    sensitivity(output(),Path(sys.argv[1]))
