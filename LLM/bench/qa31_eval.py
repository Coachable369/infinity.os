"""CPU-only signed answer and calculation audit on held-out masked stories."""
from collections import Counter
import argparse
import math
from pathlib import Path
import ast

from qa30_eval import (Grounded,Evidence,retain,metrics,folder,read,digest,require,save,output,contrast,
                       Entailment,LANGUAGE,Taxonomy,ROOT,resolve,open_verified,load_rules,check_workers,
                       COMMITMENT,replay,audit26)
from qa31_freeze import separate,references,parse,shape
from reading_cli import EVIDENCE,QUANTITIES
from quantity_reader import Quantitative,Quantities

PIN='f32e5ccc8ce4ecd76d4a59442d9aebc540ed8063d15d462e679e8386f556c30c'


# ------------------------=
# FUNC: prompts
# DESC: Bind prompts to the preregistered order and protocol.
# ------------------=
def prompts(form,pin):
    require(digest(form/'lock.json')==pin)
    for k,v in read(form/'lock.json').items():
        require(digest(form/(k+'.json'))==v)
    rows=read(form/'inputs.json')
    require(all(n==0 for q,n in rows))
    return [q for q,n in rows]


# ------------------------=
# FUNC: paired
# DESC: Count abstentions as misses and give primary credit only across both positions.
# ------------------=
def paired(keys,votes):
    cells={}
    groups={}
    for (task,g,i,side),v in zip(keys,votes,strict=True):
        require(task=='math' and side in (0,1) and type(v) in (float,int) and math.isfinite(v))
        require((i,side) not in cells and groups.setdefault(i,g)==g)
        cells[i,side]=v*(1-2*side)
    require(set(groups)==set(range(128)) and len(set(groups.values()))==128 and len(cells)==256)
    rates=[int(min(cells[i,0],cells[i,1])>0) for i in range(128)]
    flips=sum((cells[i,0]>0)-(cells[i,0]<0)!=(cells[i,1]>0)-(cells[i,1]<0) for i in range(128))
    return dict(both=sum(rates),correct=sum(x>0 for x in cells.values()),answered=sum(x!=0 for x in cells.values()),
                flips=flips,rates=rates)


# ------------------------=
# FUNC: structure
# DESC: Check each option-free prediction against the reference value and formula after inference.
# ------------------=
def structure(lines,keys,decisions):
    refs=references()
    tally=Counter()
    for q,(_,g,i,side),result in zip(lines,keys,decisions,strict=True):
        if side:
            continue
        text,options=separate(q)
        target=int(options[0])
        truth=parse(ast.parse(refs[text.lower()],mode='eval').body)
        require(truth[0]==target)
        tally['n']+=1
        if result:
            value,proof=result
            formula=shape(proof['quantities'],proof['steps'])
            require(formula[0]==value)
            tally.update(answered=1,correct=int(value==target),structural=int(formula==truth),
                         step_count=len(proof['steps']))
    return dict(tally)


# ------------------------=
# FUNC: evaluate
# DESC: Compare identical prompts, measuring full batch costs separately from diagnostic calculations.
# ------------------=
def evaluate(out,form,r):
    lines=prompts(form,PIN)
    arms={}
    for name in ('prior','difference','full'):
        r.control=name=='difference'
        start=metrics()
        votes=r.batch(lines) if name=='full' else Grounded.batch(r,lines)
        end=metrics()
        if name=='full':
            require(r.previous==arms['prior'] and all(not x or x==y for x,y in zip(r.previous,votes,strict=True)))
        arms[name]=votes
        info=dict(cpu=end[1]-start[1],wall=end[0]-start[0],peak=end[2:],counts=dict(r.counts))
        save(out,name,dict(info,predictions=votes))
        print(name,info,flush=True)
    decisions=[r.standalone(separate(q)[0]) for q in lines]
    save(out,'option_free',decisions)
    require(r.batch(lines)==arms['full'])
    hermes=read(form/'Hermes.json')
    info=hermes['resources']
    require(hermes['model']=='Hermes' and hermes['inputs']==digest(form/'inputs.json'))
    require(info['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'
            and info['executable_sha256']=='237f4bdd72bf8b52fede6e413c31706ea0f05f386098dd874c0509f26ebba7ed')
    arms['Hermes']=hermes['predictions']
    keys=read(form/'keys.json')
    summaries={k:paired(keys,v) for k,v in arms.items()}
    effects={k:contrast(summaries['full']['rates'],report['rates']) for k,report in summaries.items() if k!='full'}
    adj=0
    for i,t in enumerate(sorted(effects.values(),key=lambda row:row['p'])):
        adj=max(adj,min(1.,(len(effects)-i)*t['p']))
        t['holm']=adj
    raw=structure(lines,keys,decisions)
    print({k:{f:v for f,v in s.items() if f!='rates'} for k,s in summaries.items()},raw,effects)
    save(out,'results',dict(scores=summaries,option_free=raw,comparisons=effects,hermes=info,lock=PIN))


# ------------------------=
# FUNC: previous
# DESC: Detect new errors even when the prior reader abstained on the same prompt.
# ------------------=
def previous(out,r):
    form=folder(85572)
    lines=prompts(form,COMMITMENT)
    votes=r.batch(lines)
    require(r.previous==read(folder(85887)/'full.json')['predictions'])
    counts=Counter()
    for old,v,(tag,g,i,side) in zip(r.previous,votes,read(form/'keys.json'),strict=True):
        if old!=v:
            require(not old and tag=='math')
            counts['correct' if v*(1-2*side)>0 else 'wrong']+=1
    save(out,'preservation',dict(n=len(lines),changes=dict(counts),predictions=votes))
    print(counts)
    require(counts['wrong']==0)


# ------------------------=
# FUNC: run
# DESC: Check protected hashes and close the native process on success or failure.
# ------------------=
def run(out,args):
    pins=audit26()
    save(out,'before',pins)
    check_workers()
    model=Evidence(args.evidence,EVIDENCE)
    weights=Quantities(args.quantities,QUANTITIES)
    rules=load_rules(folder(84857)/'projections.json')
    language=Entailment(folder(84835)/'language.bin',LANGUAGE)
    taxonomy=Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip')
    _,release=resolve('0.13.0')
    engine=open_verified(release)
    try:
        r=Quantitative(engine,rules,language,taxonomy,model,weights)
        if args.mode=='history':
            replay(out,r)
            require(read(out/'CAG.json')['margins']==read(folder(85904)/'CAG.json')['margins'])
        elif args.mode=='retain':
            retain(out,r,engine)
        elif args.mode=='previous':
            previous(out,r)
        else:
            evaluate(out,args.form,r)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(after==pins)


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('mode',choices=['history','retain','previous','compare'])
    for name in ('form','evidence','quantities'):
        parser.add_argument(name,type=Path)
    run(output(),parser.parse_args())
