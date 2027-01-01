"""Read-only analysis of sealed paired traces. Resample constructions, never individual template variants."""
import numpy as np
from qa19_learn import *
from qa14_statistics import delta,wilson

# ------------------------=
# FUNC: transitions
# DESC: Separate corrected and lost answers even when aggregate accuracy ties.
# ------------------=
def transitions(new,old):
    pairs=list(zip(new,old,strict=True))
    return dict(corrected=sum(a>b for a,b in pairs),lost=sum(a<b for a,b in pairs),n=len(pairs))

# ------------------------=
# FUNC: summary
# DESC: Compare every stored decision, separately retaining traces and the locked legacy battery.
# ------------------=
def summary(out,trial,history,learn,reference_id):
    panel=panel19()
    fresh=folder(trial)
    results={}
    x=read(fresh/'trace-full.json')
    for k in ('M4','vocab','overlap','Hermes','binding','no_context','no_experience'):
        a,b=[read((folder(reference_id) if name=='Hermes' else fresh)/(name+'.json')) for name in ('full',k)]
        require(a['items']==b['items']==seal(panel['rows']))
        result=transitions(a['hits'],b['hits'])
        if (fresh/('trace-'+k+'.json')).exists():
            y=read(fresh/('trace-'+k+'.json'))
            result.update(**{field:sum(t[field]!=u[field] for t,u in zip(x,y,strict=True))
                            for field in ('specialists','bridges','final')})
        results[k]=result
    reference=read(folder(55573)/'batch.json')
    legacy=read(fresh/'integrated.json')
    require(reference['items']==legacy['items']==seal(locked()))
    results['preserved']=dict(**transitions(legacy['hits'],reference['hits']),
                                **delta(legacy['hits'],reference['hits'],8))
    results['activations']=dict(**{k:sum(len(t[k]) for t in x) for k in ('specialists','bridges')},
        latency=np.quantile([t['ns']/1e6 for t in x],[.5,.95]).tolist(),
        **{k:sum(t[k] for t in x) for k in ('lookups','retrieved','cycles','called')},
        decisions=sum(t['prior']!=t['final'] for t in x),reviewed=sum(bool(t['specialists']) for t in x))
    trials=read(folder(learn)/'learning.json')
    results['learning']={n:dict(**{k:v for k,v in a.items() if k!='rows'},
            interval=wilson(a['known'],128),reviewed=sum(bool(t['specialists']) for _,_,t in a['rows']))
            for n,a in trials.items()}
    for k in ('CAG','additional'):
        a,b=[read(folder(i)/(k+'.json')) for i in (history,55600)]
        results[k]=dict(**transitions(a['hits'],b['hits']),margins=sum(u!=v for u,v in zip(a['margins'],b['margins'],strict=True)))
    terms=read(folder(history)/'vocab.json')
    results['terms']={k:sum(t[k] for t in terms) for k in terms[0]}
    require(identities()==read(folder(55768)/'lock.json')['pins'])
    save(out,'summary',results)
    print(results['preserved'],results['activations'],results['terms'])

if __name__=='__main__':
    summary(output(),*map(int,sys.argv[1:]))
