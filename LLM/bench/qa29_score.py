"""Analyze sealed outputs after inference. No keys or norms are passed to the reader."""
from collections import defaultdict,Counter
import math
import sys

from qa14_base import ROOT,read,digest,require,save
from human import rank
sys.path.append(str(ROOT.parent/'tools/ogci'))
from score import contrast

LOCK='b527ab7809d3f86dec8a53553ed3f6236b524e18a0ec0cdf8e5751b2cdf46a5c'


# ------------------------=
# FUNC: verify
# DESC: Refuse changed ordering, cohorts, inputs, questions or labels.
# ------------------=
def verify(form):
    require(digest(form/'lock.json')==LOCK)
    for k,pin in read(form/'lock.json').items():
        require(digest(form/(k+'.json'))==pin)


# ------------------------=
# FUNC: empirical
# DESC: Report cohort ranks only. No conversion of knowledge into intelligence.
# ------------------=
def empirical(hist,raw,maximum):
    hist=dict(hist)
    r=rank(hist,raw,maximum)
    return {k:r[k] for k in ('raw','maximum','n','below','tied','percentile','rank_band_percent','outside_observed_range')}


# ------------------------=
# FUNC: scores
# DESC: Apply signed knowledge credit and strict paired credit on the two reasoning forms.
# ------------------=
def scores(keys,norms,pred):
    buckets=defaultdict(dict)
    credit=Counter()
    stats=defaultdict(Counter)
    require(len(pred)==len(keys)==960)
    for (tag,g,i,side,key),v in zip(keys,pred,strict=True):
        require(type(v) in (int,float) and math.isfinite(v))
        hit=int(v*(1-2*key)>0)
        stats[tag].update(n=1,answered=int(v!=0),raw=hit)
        if tag=='knowledge':
            if v*(1-2*side)>0:
                credit[g]+=1 if side==key else -1
                stats[tag]['selected']+=1
        else:
            cell=buckets[tag,g,i]
            require(side not in cell)
            cell[side]=hit
    arms={}
    for label in ('language','story'):
        cells=sorted((i,group,row) for (t,group,i),row in buckets.items() if t==label)
        require([i for i,g,row in cells]==list(range(160)) and all(len(r)==2 for _,_,r in cells))
        hits=[row[0]*row[1] for _,_,row in cells]
        groups=sorted(set(g for i,g,row in cells))
        means=[sum(v for v,(_,g,_) in zip(hits,cells) if g==k)/sum(g==k for i,g,row in cells) for k in groups]
        arms[label]=dict(stats[label],both=sum(hits),items=hits,group_rates=means)
    arms['knowledge']=dict(stats['knowledge'])
    arms['knowledge'].setdefault('selected',0)
    for label,n in norms.items():
        raw=sum(credit[k] for k in n['indices'])
        arms['knowledge'][label]=empirical(n['hist'],raw,5*len(n['indices']))
    return arms


# ------------------------=
# FUNC: report
# DESC: Separate paired family inference from independent premise inference and adjust three contrasts per panel.
# ------------------=
def report(form,out,arms):
    verify(form)
    hermes=read(form/'Hermes.json')
    res=hermes['resources']
    require(hermes['inputs']==digest(form/'inputs.json') and hermes['model']=='Hermes')
    require(res['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'
            and res['executable_sha256']=='237f4bdd72bf8b52fede6e413c31706ea0f05f386098dd874c0509f26ebba7ed')
    keys,norms=read(form/'keys.json'),read(form/'norms.json')
    tested={k:scores(keys,norms,v) for k,v in dict(arms,Hermes=hermes['predictions']).items()}
    effects={}
    for tag,unit in [('story','group_rates'),('language','items')]:
        tests={k:contrast(tested['full'][tag][unit],tested[k][tag][unit]) for k in ['promoted','previous','Hermes']}
        peak=0
        for i,t in enumerate(sorted(tests.values(),key=lambda t:t['p'])):
            peak=max(peak,min(1.,(len(tests)-i)*t['p']))
            t['holm']=peak
        effects[tag]=tests
        print(tag,[(k,v[tag]['both'],v[tag]['raw'],v[tag]['answered']) for k,v in tested.items()],tests)
    print('knowledge',[(k,v['knowledge']['selected'],v['knowledge']['hard']['raw'],v['knowledge']['all']['raw']) for k,v in tested.items()])
    save(out,'results',dict(arms=tested,effects=effects,lock=LOCK,hermes=digest(form/'Hermes.json'),resources=res))
