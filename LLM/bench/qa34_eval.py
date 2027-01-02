"""Matched CPU comparisons. Freeze predictions before joining labels in the scorer."""
from collections import Counter,defaultdict
from pathlib import Path
import sys
from qa33_eval import (output,require,folder,ROOT,digest,read,save,metrics,contrast,audit26,resolve,open_verified,
    Verified,load_rules,Entailment,LANGUAGE,Taxonomy,Evidence,EVIDENCE,Quantities,QUANTITIES,
    check_workers,closed,RollReader,BINARY,history,compare as rotations)
from qa29_retention import grouped,load,OGCI,profile,summarize
from qa32_eval import correct, FRESH, SPEECH, prompts
from relation_reader import Relational

FORM='f262f60c6b8d70765310de2f50b445d021f76c172200e73a00b31af7201c5f7b'
REPLICATION='fb00d0cec3ce48c599743800f107483793998cdb6682d079ea3f6c7b32b73071'
BASE='fd7f902d74b011cf3e226f97c1590b3a5cee2af450ca691002b3a08a549ddb1d'
HERMES='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'


# ------------------------=
# FUNC: predict
# DESC: Collect end-to-end timings and seal anonymous decisions before any scoring.
# ------------------=
def predict(out,tag,reader,lines):
    start=metrics()
    values=reader.batch(lines)
    end=metrics()
    res=dict(wall=end[0]-start[0],cpu=end[1]-start[1],peak=end[2:])
    save(out,tag,dict(predictions=values,usage=res,counts=dict(reader.counts)))
    return values


# ------------------------=
# FUNC: changes
# DESC: Count prior commitments lost, wrong additions, and newly supported correct responses.
# ------------------=
def changes(old,new,hits):
    delta=Counter()
    for a,b,h in zip(old,new,hits,strict=True):
        if a!=b:
            delta['drift' if a else 'recovered' if h else 'wrong']+=1
    return dict(delta)


# ------------------------=
# FUNC: fresh
# DESC: Compare both positions as one trial, retaining all abstentions and discordances.
# ------------------=
def fresh(out,form,base,reader):
    require(digest(form/'lock.json') in (FORM,REPLICATION))
    lock=read(form/'lock.json')
    require(digest(form/'inputs.json')==lock['inputs'])
    lines=[q for q,n in read(form/'inputs.json') if not n]
    old=predict(out,'prior',base,lines)
    new=predict(out,'full',reader,lines)
    require(len(new)==432 and old==reader.before_relations)
    ref=read(form/'Hermes.json')
    require(ref['inputs']==lock['inputs'] and ref['model']=='Hermes' and ref['resources']['sha256']==HERMES)
    require(digest(form/'keys.json')==lock['keys'])
    keys=read(form/'keys.json')
    report={}
    for group in ('stories','transfer'):
        arms={}
        for name,values in [('prior',old),('full',new),('Hermes',ref['predictions'])]:
            cases=defaultdict(dict)
            for (tag,family,j,side),v in zip(keys,values,strict=True):
                if tag==group:
                    cases[family,j][side]=v*(1-2*side)
            require(all(set(pair)=={0,1} for pair in cases.values()))
            hits=[int(min(pair.values())>0) for pair in cases.values()]
            families=defaultdict(list)
            for (family,_),hit in zip(cases,hits,strict=True):
                families[family].append(hit)
            arms[name]=dict(hits=hits,both=sum(hits),individual=sum(v>0 for p in cases.values() for v in p.values()),
                skipped=sum(v==0 for p in cases.values() for v in p.values()),
                family={k:sum(v)/len(v) for k,v in families.items()})
        tests={}
        for k in ('prior','Hermes'):
            x,y=arms['full'],arms[k]
            tests[k]=dict(item=contrast(x['hits'],y['hits']),
                          family=contrast(list(x['family'].values()),list(y['family'].values())))
        report[group]=dict(arms=arms,tests=tests)
        print(group,[(k,a['both'],a['individual'],a['skipped']) for k,a in arms.items()],tests,flush=True)
    hits=[v*(1-2*k[-1])>0 for k,v in zip(keys,new,strict=True)]
    delta=changes(old,new,hits)
    print(delta,flush=True)
    save(out,'fresh',dict(form=digest(form/'lock.json'),groups=report,delta=delta))
    require(set(delta)=={'recovered'})


# ------------------------=
# FUNC: retained
# DESC: Require original margins everywhere except previously unanswered and newly correct choices.
# ------------------=
def retained(out,r,engine,lock):
    report={}
    for tag,pins in lock['forms'].items():
        src=folder(82345) if tag=='language' else folder(81411) if tag=='paired' else folder(76537)/tag
        key='order.json' if tag=='paired' else 'keys.json'
        prior=folder(91165)/(tag+'.json')
        require(pins==[digest(src/f) for f in ('inputs.json',key,'Hermes.json')]+[digest(prior)])
        votes=[]
        for g in grouped(read(src/'inputs.json'),16384):
            if g[0][1]:
                engine.respond('/reset')
                votes.append(str(engine.respond(g[0][0]).get('reply','')))
            else:
                votes.extend(r.batch([q for q,n in g]))
        save(out,tag,dict(predictions=votes))
        keys=read(src/key)
        old=read(prior)['predictions']
        ref=read(src/'Hermes.json')
        require(ref['inputs']==pins[0] and ref['model']=='Hermes')
        scores={}
        for name,values in [('Hermes',ref['predictions']),('prior',old),('full',votes)]:
            if tag=='ogci':
                _,keys=load(src,OGCI)
                hits=correct(keys,values)
                p=profile(keys,dict(predictions=values,resources={}))
                scores[name]=[p['correct'],p['answered'],p['orders']['both']]
                save(out,'profile-'+name,p)
            else:
                column={'language':-1,'transfer':2,'external':1,'paired':1}[tag]
                hits=[int(v*(1-2*k[column])>0) for k,v in zip(keys,values,strict=True)]
                scores[name]=[sum(hits),sum(bool(v) for v in values)]
                if tag=='paired':
                    scores[name].append(summarize(values,keys)['both'])
        report[tag]=dict(n=len(votes),delta=changes(old,votes,hits),scores=scores)
        print(tag,report[tag],flush=True)
    save(out,'retained',report)
    require(sum(a['n'] for a in report.values())==6269)
    require(all(set(a['delta'])<={'recovered'} for a in report.values()))


# ------------------------=
# FUNC: run
# DESC: Retain the immutable release, optional rotation worker and all protected identities.
# ------------------=
def run(out,mode,form=None,candidate=Relational,pass_reference=None):
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    guard=audit26()
    require(guard==lock['before'] and digest(BINARY)==lock['binary'])
    require(digest(folder(91029)/'CAG.json')==lock['history'])
    save(out,'before',guard)
    check_workers()
    engine=open_verified(resolve('0.13.0')[1])
    try:
        cfg=(load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
             Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
             Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        parent=RollReader(engine,lock['binary'])
        r=candidate(parent,*cfg)
        if mode=='fresh':
            fresh(out,form,Verified(parent,*cfg),r)
        elif mode=='wide':
            retained(out,r,engine,lock)
        elif mode=='closed':
            closed(out,r)
            for key in ('old','recent'):
                require(read(out/(key+'.json'))==read(folder(91215)/(key+'.json')))
            for name,source,pin,prior in (
                    ('fresh',88029,FRESH,folder(88693)/'fresh-full.json'),
                    ('language',88192,SPEECH,folder(88693)/'language-full.json'),
                    ('replication',88679,'8c115594c7869985ad7b06ec256c970e731510176e52f8fb41e09851a917f80c',
                     folder(88736)/'verified.json')):
                values=predict(out,name,r,prompts(folder(source),pin))
                require(values==read(prior)['predictions'])
        elif mode=='rotation':
            rotations(out,Verified(engine,*cfg),r)
            for key in (89561,89801,89999,90303):
                name=str(key)+'roll.json'
                require(read(out/name)['predictions']==read(folder(91121)/name)['predictions'])
        elif mode=='history':
            try:
                history(out,r,pass_reference)
            finally:
                if (out/'CAG.json').exists():
                    require(read(out/'CAG.json')['margins']==read(folder(91029)/'CAG.json')['margins'])
        else:
            raise ValueError('unsupported mode')
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(after==guard and digest(BINARY)==lock['binary'])


if __name__=='__main__':
    run(output(),sys.argv[1],Path(sys.argv[2]) if len(sys.argv)>2 else None)
