"""Pin both readers, store predictions before scoring, and reject any newly wrong decisions."""
from collections import Counter,defaultdict
import sys
from qa34_eval import (output,require,folder,ROOT,digest,read,save,metrics,contrast,audit26,resolve,open_verified,
    load_rules,Entailment,LANGUAGE,Taxonomy,Evidence,EVIDENCE,Quantities,QUANTITIES,check_workers,
    RollReader,BINARY,grouped,load,OGCI,profile,summarize,correct,Relational,BASE,HERMES,predict,changes)
from composition_reader import Composed,ProofFirst

FORMS={94111:'1fe2178ae016b2372c3d85a6ed973467a21623a92f576106adfc4ec6d3120a99',
       94605:'60e408d22524c5e3ed8127406697b6c673455361dcc1d14eaa0c449b4dce4e50',
       94215:'3037b559c5b9748e517584c79ba63a4e102f812e238eefd96c436f60c9c119fa'}


# ------------------------=
# FUNC: comparisons
# DESC: Keep the family, rather than each answer presentation, as the primary sampling unit.
# ------------------=
def comparisons(arms):
    a=arms['full']
    return {k:contrast(list(a.values()),[b[f] for f in a]) for k,b in arms.items() if k!='full'}


# ------------------------=
# FUNC: fresh
# DESC: Require both answer orders and score all omissions as failures.
# ------------------=
def fresh(out,source,base,r,diagnostic):
    src=folder(source)
    pin=digest(src/'lock.json')
    require(pin in FORMS.values())
    lock=read(src/'lock.json')
    require(lock['inputs']==digest(src/'inputs.json'))
    lines=[q for q,n in read(src/'inputs.json') if not n]
    old=predict(out,'prior',base,lines)
    new=predict(out,'full',r,lines)
    trial=predict(out,'trial',diagnostic,lines)
    require(old==diagnostic.before_composition)
    if pin==FORMS[94605]:
        original={q.split(' A) ')[0] for q,_ in read(folder(94215)/'inputs.json')}
        require(all(q.split(' A) ')[0] not in original for q in lines))
    require(old==r.before_composition and digest(src/'keys.json')==lock['keys'])
    ref=read(src/'Hermes.json')
    require(ref['inputs']==lock['inputs'] and ref['model']=='Hermes' and ref['resources']['sha256']==HERMES)
    keys=read(src/'keys.json')
    report={}
    for name,values in [('Hermes',ref['predictions']),('prior',old),('trial',trial),('full',new)]:
        items=defaultdict(dict)
        hits=[]
        for (family,j,side),v in zip(keys,values,strict=True):
            hits.append(int(v*(1-2*side)>0))
            items[family,j][side]=hits[-1]
        require(len(items)*2==len(lines) and all(set(v)=={0,1} for v in items.values()))
        both={k:min(p.values()) for k,p in items.items()}
        fam=defaultdict(list)
        for (f,_),h in both.items(): fam[f].append(h)
        report[name]=dict(hits=list(both.values()),both=sum(both.values()),answered=sum(map(bool,values)),
                          individual=sum(hits),families={f:sum(v)/len(v) for f,v in fam.items()})
    delta=changes(old,new,hits)
    tests=comparisons({k:v['families'] for k,v in report.items()})
    pairs={k:contrast(report['full']['hits'],report[k]['hits']) for k in ('prior','Hermes')}
    diagnostic_delta=changes(new,trial,[v*(1-2*k[-1])>0 for v,k in zip(trial,keys,strict=True)])
    diagnostic_delta['lost']=sum(h and v*(1-2*k[-1])<=0 for h,v,k in zip(hits,trial,keys,strict=True))
    exploratory=contrast(report['trial']['hits'],report['Hermes']['hits'])
    save(out,'result',dict(arms=report,delta=delta,family=tests,problem=pairs,source=source,
                           diagnostic=diagnostic_delta,exploratory=exploratory))
    print(source,{k:(v['both'],v['individual'],v['answered']) for k,v in report.items()},delta,tests,pairs)
    require(set(delta)<={'recovered'})
    require(not diagnostic_delta['lost'])


# ------------------------=
# FUNC: retained
# DESC: Replay immutable development and confirmation forms against the latest signed decisions.
# ------------------=
def retained(out,r,engine,lock,mode):
    report={}
    for tag,pins in lock['forms'].items():
        if (tag=='ogci')!=(mode=='ogci'): continue
        src=folder(82345) if tag=='language' else folder(81411) if tag=='paired' else folder(76537)/tag
        key='order.json' if tag=='paired' else 'keys.json'
        require(pins==[digest(src/f) for f in ('inputs.json',key,'Hermes.json')]+[digest(folder(91165)/(tag+'.json'))])
        votes=[]
        start=metrics()
        for g in grouped(read(src/'inputs.json'),16384):
            if g[0][1]:
                engine.respond('/reset')
                votes.append(str(engine.respond(g[0][0]).get('reply','')))
            else:
                votes.extend(r.batch([q for q,n in g]))
        end=metrics()
        save(out,tag,dict(predictions=votes,counts=dict(r.counts),wall=end[0]-start[0],cpu=end[1]-start[1],peak=end[2:]))
        keys=read(src/key)
        old=read(folder(93298)/(tag+'.json'))['predictions']
        ref=read(src/'Hermes.json')
        require(ref['inputs']==pins[0] and ref['model']=='Hermes')
        scores={}
        families={}
        for name,values in [('Hermes',ref['predictions']),('prior',old),('full',votes)]:
            if tag=='ogci':
                _,keys=load(src,OGCI)
                hits=correct(keys,values)
                p=profile(keys,dict(predictions=values,resources={}))
                scores[name]=[p['correct'],p['answered'],p['orders']['both']]
                families[name]=p['families']
                save(out,'profile-'+name,p)
            else:
                column={'language':-1,'transfer':2,'external':1,'paired':1}[tag]
                hits=[int(v*(1-2*k[column])>0) for k,v in zip(keys,values,strict=True)]
                scores[name]=[sum(hits),sum(bool(v) for v in values)]
                if tag=='paired':
                    scores[name].append(summarize(values,keys)['both'])
        report[tag]=dict(n=len(votes),delta=changes(old,votes,hits),scores=scores)
        print(tag,report[tag],flush=True)
        if tag=='ogci':
            subsets=defaultdict(Counter)
            for k,a,b,h in zip(keys,old,votes,hits,strict=True):
                if k['split']=='final' and not a:
                    subsets[k['family']]['correct' if h else 'wrong' if b else 'skipped']+=1
            require(sum(sum(v.values()) for v in subsets.values())==2126)
            print('open', {k:dict(v) for k,v in subsets.items() if v['skipped'] or v['wrong']})
            print(comparisons(families))
            save(out,'recovery',dict(families=subsets,tests=comparisons(families)))
    save(out,'retained',report)
    require(sum(a['n'] for a in report.values())==(2989 if mode=='ogci' else 3280))
    require(all(set(a['delta'])<={'recovered'} for a in report.values()))


# ------------------------=
# FUNC: run
# DESC: Load the pinned CPU runtime and verify protected artifacts again on exit.
# ------------------=
def run(out,mode):
    if mode in ('history','closed','rotation'):
        from qa34_eval import run as replay
        prior=None
        if mode=='history':
            path=folder(93356)/'CAG.json'
            require(digest(path)=='88ffc8d3dbabf3ec977861ca5791c18b8939614f699dd7bbde3948e9297de937')
            prior=read(path)
        return replay(out,mode,candidate=Composed,pass_reference=prior)
    path=folder(92232)/'baseline.json'
    require(digest(path)==BASE)
    lock=read(path)
    guard=audit26()
    require(guard==lock['before'] and digest(BINARY)==lock['binary'])
    save(out,'before',guard)
    check_workers()
    engine=open_verified(resolve('0.13.0')[1])
    try:
        cfg=(load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
             Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
             Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        parent=RollReader(engine,lock['binary'])
        r=Composed(parent,*cfg)
        if mode in ('ogci','wide'):
            retained(out,r,engine,lock,mode)
        elif mode=='repeat':
            for i,j in ((92274,93262),(92967,93278)):
                require(digest(folder(i)/'inputs.json')==read(folder(i)/'lock.json')['inputs'])
                predictions=predict(out,str(i),r,[q for q,n in read(folder(i)/'inputs.json') if not n])
                require(predictions==read(folder(j)/'full.json')['predictions'])
        else:
            fresh(out,int(mode),Relational(parent,*cfg),r,ProofFirst(parent,*cfg))
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(after==guard and digest(BINARY)==lock['binary'])


if __name__=='__main__':
    run(output(),sys.argv[1])
