"""Prospective comparisons and strict item-level preservation for the verification layer."""
from collections import Counter,defaultdict
from pathlib import Path
import argparse
from qa31_eval import (PIN,COMMITMENT,folder,read,digest,require,save,output,contrast,metrics,Grounded,
                       Entailment,LANGUAGE,Taxonomy,ROOT,resolve,open_verified,load_rules,check_workers,
                       replay,audit26,prompts,Quantitative,Quantities,QUANTITIES,Evidence,EVIDENCE,
                       separate,structure)
from qa30_eval import summaries,verify,grouped,PIN as PAIR_PIN
from verified_reader import Verified,Exploratory
from qa29_retention import load,OGCI
from score import correct

FRESH='6ef224ad81fa40851d9f0a8bd6d177bcbb244307ee8bb5fd7f2726afe488ed63'
SPEECH='fa89dde5fc12ed7ae11e6cc6329de121d9e5756d3cc7da25a8768b6af11332ee'


# ------------------------=
# FUNC: transitions
# DESC: Count lost correct answers and newly wrong votes separately from recoveries.
# ------------------=
def transitions(keys,old,new):
    counts=defaultdict(Counter)
    for (tag,g,i,side),x,y in zip(keys,old,new,strict=True):
        if x!=y:
            a,b=x*(1-2*side),y*(1-2*side)
            counts[tag].update(changed=1,lost=int(a>0 and b<=0),wrong=int(a>=0 and b<0),
                               recovered=int(a<=0 and b>0),fixed=int(a<0 and b>0),retracted=int(a<0 and b==0))
    return dict(counts)


# ------------------------=
# FUNC: closed
# DESC: Compare both earlier panels to frozen answers without passing any keys into the reader.
# ------------------=
def closed(out,reader):
    report={}
    for tag,form,lock,path in [('old',folder(85572),COMMITMENT,folder(86686)/'preservation.json'),
                               ('recent',folder(86456),PIN,folder(86699)/'full.json')]:
        lines=prompts(form,lock)
        votes=reader.batch(lines)
        old=read(path)['predictions']
        keys=read(form/'keys.json')
        changes=transitions(keys,old,votes)
        require(all(not a or a==b for a,b in zip(reader.previous,votes,strict=True)))
        if tag=='old':
            require(reader.previous==read(folder(85887)/'full.json')['predictions'])
        report[tag]=dict(n=len(lines),changes=changes,counts=dict(reader.counts))
        save(out,tag,dict(predictions=votes))
    print(report,flush=True)
    save(out,'preservation',report)
    require(report['old']['changes']['math']['fixed']==6)
    require(not any(t['lost'] or t['wrong'] for v in report.values() for t in v['changes'].values()))


# ------------------------=
# FUNC: wide
# DESC: Require exact R0031 retention and independently rescore all differences from R0030.
# ------------------=
def wide(out,r,engine):
    report={}
    for tag in ('ogci','transfer','external','paired','language'):
        if tag=='language':
            src=folder(82345)
            verify(src)
        else:
            src=folder(81411) if tag=='paired' else folder(76537)/tag
            expected=PAIR_PIN if tag=='paired' else read(folder(81032)/(tag+'.json'))['inputs']
            require(digest(src/'inputs.json')==expected)
        pred=[]
        for g in grouped(read(src/'inputs.json'),16384):
            if g[0][1]:
                engine.respond('/reset')
                pred.append(str(engine.respond(g[0][0]).get('reply','')))
            else:
                pred.extend(r.batch([q for q,n in g]))
        old,prior=[read(folder(i)/(tag+'.json'))['predictions'] for i in (85874,86576)]
        save(out,tag,dict(predictions=pred))
        vs30=[i for i,(a,b) in enumerate(zip(old,pred,strict=True)) if a!=b]
        vs31=sum(a!=b for a,b in zip(prior,pred,strict=True))
        report[tag]=dict(n=len(pred),vs30=len(vs30),vs31=vs31)
        if tag=='ogci':
            _,keys=load(src,OGCI)
            hits=correct(keys,pred)
            report[tag]['new_errors']=sum(not hits[i] or bool(old[i]) for i in vs30)
            report[tag]['final']=sum(h for h,k in zip(hits,keys) if k['split']=='final')
        print(tag,report[tag],flush=True)
    save(out,'retention',report)
    require(sum(t['n'] for t in report.values())==6269)
    require(not any(t['vs31'] or t.get('new_errors') for t in report.values()))
    require(not any(t['vs30'] for k,t in report.items() if k!='ogci'))


# ------------------------=
# FUNC: pairs
# DESC: Score position-cancelled margins and retain strict paired credit for every premise.
# ------------------=
def pairs(keys,votes):
    cells=defaultdict(dict)
    for (tag,g,i,side),v in zip(keys,votes,strict=True):
        require(side in (0,1) and side not in cells[tag,i])
        cells[tag,i][side]=v*(1-2*side)
    result={}
    for task in sorted({t for t,i in cells}):
        rows=[p for (t,i),p in sorted(cells.items()) if t==task]
        require(len(rows)==(128 if task=='speech' else 96) and all(len(p)==2 for p in rows))
        result[task]=dict(cancelled=sum(p[0]+p[1]>0 for p in rows),ties=sum(p[0]+p[1]==0 for p in rows))
        if task=='speech':
            rates=[int(min(p.values())>0) for p in rows]
            result[task].update(both=sum(rates),rates=rates,answered=sum(v!=0 for p in rows for v in p.values()),
                                correct=sum(v>0 for p in rows for v in p.values()))
    return result


# ------------------------=
# FUNC: compare
# DESC: Freeze candidate outputs before joining assessment labels or comparator predictions.
# ------------------=
def compare(out,r,base,form,language):
    failures=[]
    for tag,src,pin in [('fresh',form,FRESH),('language',language,SPEECH)]:
        lines=prompts(src,pin)
        arms={}
        for name,reader in [('prior',base),('heuristic',base),('full',r)]:
            if name=='heuristic' and tag=='language':
                continue
            reader.control=name=='heuristic'
            start=metrics()
            votes=Grounded.batch(reader,lines) if reader.control else reader.batch(lines)
            end=metrics()
            arms[name]=votes
            info=dict(cpu=end[1]-start[1],wall=end[0]-start[0],peak=end[2:],counts=dict(reader.counts))
            save(out,tag+'-'+name,dict(info,predictions=votes))
            print(tag,name,info,flush=True)
        require(r.batch(lines)==arms['full'])
        raw=[r.standalone(separate(q)[0]) for q in lines] if tag=='fresh' else []
        if raw:
            save(out,'standalone',raw)
        ref=read(src/'Hermes.json')
        info=ref['resources']
        require(ref['model']=='Hermes' and ref['inputs']==digest(src/'inputs.json'))
        require(info['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'
                and info['executable_sha256']=='237f4bdd72bf8b52fede6e413c31706ea0f05f386098dd874c0509f26ebba7ed')
        arms['Hermes']=ref['predictions']
        keys=read(src/'keys.json')
        report={}
        for name,v in arms.items():
            stats=pairs(keys,v)
            if tag=='fresh':
                for task,t in summaries(keys,v).items():
                    stats[task].update(t)
            report[name]=stats
        effects={}
        for task in report['full']:
            tests={k:contrast(report['full'][task]['rates'],row[task]['rates']) for k,row in report.items() if k!='full'}
            adj=0
            for i,t in enumerate(sorted(tests.values(),key=lambda k:k['p'])):
                adj=max(adj,min(1.,(len(tests)-i)*t['p']))
                t['holm']=adj
            effects[task]=tests
            print(task,{k:[s[task][p] for p in ('both','correct','answered','cancelled')] for k,s in report.items()},tests)
        math=[i for i,k in enumerate(keys) if k[0]=='math']
        open_score=structure(*[[arr[i] for i in math] for arr in (lines,keys,raw)]) if math else {}
        changes=transitions(keys,arms['prior'],arms['full'])
        print(changes,open_score,flush=True)
        save(out,tag+'-results',dict(scores=report,effects=effects,hermes=info,lock=pin,changes=changes,raw=open_score))
        failures.extend(t for t in changes.values() if t['lost'] or t['wrong'])
    require(not failures)


# ------------------------=
# FUNC: run
# DESC: Keep production assets immutable and report even a rejected candidate.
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
        config=(engine,rules,language,taxonomy,model,weights)
        r=(Exploratory if args.mode=='exploratory' else Verified)(*config)
        if args.mode=='history':
            replay(out,r)
            require(read(out/'CAG.json')['margins']==read(folder(86577)/'CAG.json')['margins'])
        elif args.mode=='wide':
            wide(out,r,engine)
        elif args.mode=='closed':
            closed(out,r)
        else:
            compare(out,r,Quantitative(*config),args.form,args.language)
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(after==pins)


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('mode',choices=['history','wide','closed','compare','exploratory'])
    for name in ('form','language','evidence','quantities'):
        parser.add_argument(name,type=Path)
    run(output(),parser.parse_args())
