"""Evaluate sealed CPU readers against identically presented trials, reporting every harmful change."""
import sys
from qa32_eval import (output,require,folder,ROOT,digest,read,save,metrics,contrast,audit26,resolve,open_verified,
                       Verified,load_rules,Entailment,LANGUAGE,Taxonomy,Evidence,EVIDENCE,Quantities,QUANTITIES,
                       check_workers,wide,closed)
from roll_reader import RollReader,BINARY
from qa27_history import (questions,seal,checkpoint,paired_index,signals,extra,evaluate,time,np)
from qa31_ranks import RESULTS,fingerprint
from matched import evaluate as assess

LEX='569b061b07956a6602b1ef9842c846e71c9217a72b1f549ca44698e8621a30f3'
PANELS={
    90303:('83754b68df8e170622b125443b8339c265f61b26d07c174f44b323e397b72c0f',
           '8672822554b71793dc72002dfa8d007ee0342f016e2d4f38043a31c7daae87e4'),
    89801:('51692cff372c317c23555f9e811fd6d74b97e478df9a5c3df511510b017ad8a0',
           '7ca10a8fc0f6570d6dee4748d98684ccba800fb49cadc603325099cd5de49302'),
    89999:('38dfff9542f3c729493053f30b166902141a2fdae5fb7bc45889d3185bfaacbc',
           '8ef3177362666a7469331c9eee692ec1b51571cbeb0779691179c597a3f95057')}


# ------------------------=
# FUNC: compare
# DESC: Freeze both Ariaes decisions before disclosing scored outcomes or opening Hermes observations.
# ------------------=
def compare(out,prior,reader):
    failed=[]
    for form in [89561,89801,89999,90303]:
        src=folder(form)
        lex=form==89561
        if lex:
            require(digest(src/'lock.json')==LEX)
            lock=read(src/'lock.json')
            inputs,keys=lock['inputs'],lock['keys']
        else:
            inputs,keys=PANELS[form]
        require(digest(src/'inputs.json')==inputs)
        lines=[q for q,n in read(src/'inputs.json') if n==0]
        predictions={}
        for label,r in [('prior',prior),('roll',reader)]:
            start=metrics()
            v=r.batch(lines)
            end=metrics()
            predictions[label]=v
            usage=dict(wall=end[0]-start[0],cpu=end[1]-start[1],rss=end[2:])
            save(out,str(form)+label,dict(predictions=v,usage=usage))
            if label=='roll':
                require(all(t['prior']==x for t,x in zip(r.traces,predictions['prior'],strict=True) if 'pose' in t))
        ref=read(src/'Hermes.json')
        require(ref['inputs']==inputs and ref['model']=='Hermes' and
                ref['resources']['sha256']=='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2')
        predictions['Hermes']=ref['predictions']
        path=src/('keys.json' if lex else 'controls.json')
        require(digest(path)==keys)
        rows=read(path)
        if not lex:
            require(lines==[q for q,y in rows])
        results={}
        for label,values in predictions.items():
            margins=[v*(2*k[-1]-1) for v,k in zip(values,rows,strict=True)]
            if lex:
                pos={(i,j):m for (i,j,_),m in zip(rows,margins,strict=True)}
                hits=[int(min(pos[i,0],pos[i,1])>0) for i in range(128)]
            else:
                hits=[int(m>0) for m in margins]
            results[label]=dict(hits=hits,correct=sum(hits),individual=sum(m>0 for m in margins),
                                skipped=margins.count(0))
        a,b=[results[k]['hits'] for k in ['prior','roll']]
        losses=[i for i,(x,y) in enumerate(zip(a,b,strict=True)) if x>y]
        failed.extend([form]*len(losses))
        tests={k:contrast(b,results[k]['hits']) for k in ['prior','Hermes']}
        save(out,str(form)+'-scores',dict(results=results,losses=losses,tests=tests))
        print(form,[(k,r['correct'],r['individual']) for k,r in results.items()],losses,tests['prior'],flush=True)
    require(not failed)


# ------------------------=
# FUNC: run
# DESC: Use the standard optional reader stack with preflight and postflight protection checks.
# ------------------=
def run(out,pin,mode):
    guard=audit26()
    save(out,'before',guard)
    require(guard==read(folder(89402)/'baseline.json')['pins'])
    check_workers()
    engine=open_verified(resolve('0.13.0')[1])
    try:
        cfg=(load_rules(folder(84857)/'projections.json'),Entailment(folder(84835)/'language.bin',LANGUAGE),
             Taxonomy(ROOT.parent/'build/ariaes/wordnet.zip'),Evidence(folder(85858)/'evidence.bin',EVIDENCE),
             Quantities(folder(86532)/'quantity.bin',QUANTITIES))
        r=Verified(RollReader(engine,pin),*cfg)
        if mode=='compare':
            compare(out,Verified(engine,*cfg),r)
        elif mode=='wide':
            wide(out,r,engine)
        elif mode=='closed':
            closed(out,r)
        elif mode=='history':
            history(out,r)
        else:
            raise ValueError('unknown mode')
    finally:
        engine.close()
        after=audit26()
        save(out,'after',after)
        require(guard==after and digest(BINARY)==pin)


# ------------------------=
# FUNC: history
# DESC: Require original margins prior to review, exact nonvisual retention and matched performance.
# ------------------=
def history(out,r,pass_reference=None):
    ref=folder(88784)
    battery=questions(out)
    rows,human,tasks,*_=battery
    unique=list(dict.fromkeys(human+[q for _,q,_ in rows]))
    require(len(unique)==6570 and seal(unique)==read(folder(45573)/'lock.json')['questions'])
    require(seal(rows)==read(folder(46105)/'lock.json')['history'])
    start=metrics()
    values=r.batch(unique)
    checkpoint(out,'CAG',unique,battery,values,start)
    signals(out,'history',r)
    a,b=[read(p/'CAG.json') for p in (ref,out)]
    report=paired_index(tasks,a['human'],b['human'])
    path=RESULTS/"hermes.json"
    require(digest(path)=="bbfd8f84ab493aa975032aaf460621da4bc1250e85cf8233e248d2ebbaa81751")
    archive=read(path)
    require(archive["sha256"]==fingerprint(human))
    save(out,"matched",assess(tasks,battery[3],[x-y for x,y in archive["logits"]]))
    require(a['hits']==b['hits'] and a['scores']==b['scores'])
    changed=0
    for x,y,t in zip(a['margins'],values,r.traces,strict=True):
        if 'pose' in t:
            require(t['prior']==x and t['final']==y)
        if x!=y:
            require(t['pose']['views']==4 and t['changed'] and x*y<0)
            changed+=1
    require(changed==report['wins']+report['losses'])
    report.update(seconds=b['elapsed'],cpu=b['cpu'],rate=sum(b['hits'])/b['cpu'],rss=b['rss'])
    print(report,flush=True)
    more=extra()
    require(len(more)==3960)
    margins=r.batch([q for _,q,_ in more])
    evaluate(out,'additional',more,margins)
    signals(out,'supplement',r)
    require(read(out/'additional.json')==read(ref/'additional.json'))
    latencies=[]
    for i in range(0,len(unique),137):
        s=time.perf_counter()
        value=r.batch([unique[i]])[0]
        latencies.append(1000*(time.perf_counter()-s))
        require(value==values[i])
    median,p95=np.quantile(latencies,[.5,.95]).tolist()
    report.update(median=median,p95=p95,worker=digest(BINARY),
        performance=report['rate']>=659 and b['elapsed']<=6.08 and median<=303 and p95<=330)
    if pass_reference is None:
        # Reproduce the original study under its original minimum-gain rule.
        report['gain']=report['points']>=5 and report['losses']==0
        passed=report['gain']
    else:
        previous=pass_reference['human']
        report['pass_delta']=paired_index(tasks,previous,b['human'])
        report['retained']=index_retained(report['pass_delta']) and report['losses']==0
        passed=report['retained']
    save(out,'regression',dict(report=report,latencies=latencies))
    print(report,flush=True)
    require(passed and report['performance'])


# ------------------------=
# FUNC: index_retained
# DESC: Accept a tie on the matched cohort, rejecting losses even if the aggregate rises.
# ------------------=
def index_retained(delta):
    return delta['points']>=0 and delta['losses']==0


if __name__=='__main__':
    run(output(),sys.argv[1],sys.argv[2])
