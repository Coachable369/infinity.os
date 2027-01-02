"""Paired evaluation of evidence ranking with complete preservation of earlier reader decisions."""
from collections import Counter, defaultdict
from math import isfinite
from pathlib import Path
import argparse

from qa27_history import replay,metrics,output,read,save,digest,require,folder,audit26,ROOT
from reading_cli import check_workers,resolve,open_verified,load_rules,Entailment,LANGUAGE,Taxonomy
from evidence_reader import Grounded,Evidence
from qa29_score import contrast,verify
from qa29_retention import grouped,PIN

COMMITMENT='778549909dcf4cef87ec41a587d1ef84cc5858018f2068cc485b32ba7ad1416d'


# ------------------------=
# FUNC: summaries
# DESC: Pair all presentations and retain group-level results for inference.
# ------------------=
def summaries(keys,values):
    cases=defaultdict(dict)
    for (task,group,i,side),v in zip(keys,values,strict=True):
        cell=cases[task,group,i]
        require(side in (0,1) and side not in cell and type(v) in (float,int) and isfinite(v))
        cell[side]=v*(1-2*side)
    result={}
    for name in ['reading','math']:
        groups=defaultdict(list)
        tally=Counter(total=0,both=0,answered=0,correct=0,order_sensitive=0)
        indices=set()
        for (task,group,i),pair in cases.items():
            if name!=task:
                continue
            require(len(pair)==2 and i not in indices)
            indices.add(i)
            both=int(min(pair.values())>0)
            groups[group].append(both)
            tally.update(total=1,both=both,correct=sum(x>0 for x in pair.values()),
                         answered=sum(x!=0 for x in pair.values()),
                         order_sensitive=int((pair[0]>0)-(pair[0]<0)!=(pair[1]>0)-(pair[1]<0)))
        require(indices==set(range(96)))
        result[name]=dict(tally,rates=[sum(v)/len(v) for k,v in sorted(groups.items())])
    require(len(cases)==192)
    return result


# ------------------------=
# FUNC: score
# DESC: Join answer keys after inference, using article and number-masked story clusters.
# ------------------=
def score(out,form,arms):
    baseline=read(form/'Hermes.json')
    info=baseline['resources']
    require(baseline['inputs']==digest(form/'inputs.json') and baseline['model']=='Hermes')
    require(info['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'
            and info['executable_sha256']=='237f4bdd72bf8b52fede6e413c31706ea0f05f386098dd874c0509f26ebba7ed')
    arms['Hermes']=baseline['predictions']
    keys=read(form/'keys.json')
    scores={name:summaries(keys,v) for name,v in arms.items()}
    effects={}
    for task in ('reading','math'):
        tests={name:contrast(scores['full'][task]['rates'],s[task]['rates']) for name,s in scores.items()
               if name in ('prior','heuristic','Hermes')}
        adj=0
        for i,t in enumerate(sorted(tests.values(),key=lambda k:k['p'])):
            adj=max(adj,min(1.,(len(tests)-i)*t['p']))
            t['holm']=adj
        effects[task]=tests
        print(task,{name:[v[task][k] for k in ('both','correct','answered','order_sensitive')]
                    for name,v in scores.items()},tests)
    save(out,'results',dict(arms=scores,effects=effects,hermes=info,lock=COMMITMENT))


# ------------------------=
# FUNC: compare
# DESC: Hold all upstream weights fixed and capture only actual changes.
# ------------------=
def compare(out,form,engine,language,rules,taxonomy,model):
    require(digest(form/'lock.json')==COMMITMENT)
    for k,pin in read(form/'lock.json').items():
        require(digest(form/(k+'.json'))==pin)
    inputs=read(form/'inputs.json')
    require(len(inputs)==384 and all(n==0 for q,n in inputs))
    lines=[q for q,n in inputs]
    arms={}
    for name in ('prior','heuristic','full'):
        reader=Grounded(engine,rules,language,taxonomy,model,name=='heuristic')
        start=metrics()
        if name=='prior':
            from reading_experiment import Reading
            values=Reading.batch(reader,lines)
        else:
            values=reader.batch(lines)
            require(reader.prior==arms['prior'])
            require(all(not a or a==b for a,b in zip(arms['prior'],values,strict=True)))
        stop=metrics()
        arms[name]=values
        record=dict(cpu=stop[1]-start[1],wall=stop[0]-start[0],peak=stop[2:],counts=dict(reader.counts),
                    reasons=dict(Counter(t['semantic']['reason'] for t in reader.traces)))
        print(name,record,flush=True)
        save(out,name,dict(record,predictions=values))
    score(out,form,arms)


# ------------------------=
# FUNC: retain
# DESC: Replay previous prompts blind and require identical decisions for every response.
# ------------------=
def retain(out,reader,engine):
    panels={}
    for tag in ('ogci','transfer','external','paired','language'):
        if tag=='language':
            form=folder(82345)
            verify(form)
            prior=folder(84857)/'full.json'
        else:
            form=folder(81411) if tag=='paired' else folder(76537)/tag
            expected=PIN if tag=='paired' else read(folder(81032)/(tag+'.json'))['inputs']
            require(digest(form/'inputs.json')==expected)
            prior=folder(84847)/(tag+'.json')
        pred=[]
        for g in grouped(read(form/'inputs.json'),16384):
            if g[0][1]:
                engine.respond('/reset')
                pred.append(str(engine.respond(g[0][0]).get('reply','')))
            else:
                pred.extend(reader.batch([q for q,n in g]))
        save(out,tag,dict(predictions=pred))
        old=read(prior)['predictions']
        diff=sum(x!=y for x,y in zip(old,pred,strict=True))
        panels[tag]=dict(n=len(pred),changed=diff,reference=digest(prior))
        print(tag,panels[tag],flush=True)
    save(out,'retention',panels)
    require(sum(s['n'] for s in panels.values())==6269 and not any(s['changed'] for s in panels.values()))


# ------------------------=
# FUNC: run
# DESC: Bind all artifact identities, isolate run outputs and repeat checks after worker closure.
# ------------------=
def run(out,args):
    pins=audit26()
    save(out,'before',pins)
    check_workers()
    model=Evidence(args.weights,args.pin)
    rules=load_rules(folder(84857)/'projections.json')
    language=Entailment(folder(84835)/'language.bin',LANGUAGE)
    taxonomy=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')
    _,release=resolve('0.13.0')
    engine=open_verified(release)
    try:
        reader=Grounded(engine,rules,language,taxonomy,model)
        if args.mode=='history':
            replay(out,reader)
            require(read(out/'CAG.json')['margins']==read(folder(84903)/'CAG.json')['margins'])
        elif args.mode=='retain':
            retain(out,reader,engine)
        else:
            compare(out,args.form,engine,language,rules,taxonomy,model)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(after==pins)


if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('mode',choices=['compare','history','retain'])
    p.add_argument('form',type=Path)
    p.add_argument('weights',type=Path)
    p.add_argument('pin')
    run(output(),p.parse_args())
