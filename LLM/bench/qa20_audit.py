"""Score saved predictions, audit interventions on prior panels, never fit or edit locks."""
from qa20_eval import *

# ------------------------=
# FUNC: contrast
# DESC: Keep gains and losses even if they cancel.
# ------------------=
def contrast(a,b):
    return dict(gains=sum(x>y for x,y in zip(a,b,strict=True)),
                losses=sum(x<y for x,y in zip(a,b,strict=True)),blocks=delta(a,b,8))

# ------------------------=
# FUNC: audit
# DESC: Preserve original graph measurements and compute a case-normalized diagnostic.
# ------------------=
def audit(out,src,engine,db):
    cfg,rows=panel20()
    traces=read(src/'trace-ACA.json')
    require(len(rows)==len(traces)==256)
    report=observations(rows,traces)
    save(out,'normalized',report)
    eligible=[t for t in traces if t['called']]
    results=dict(selected=Counter(t.get('selected') or 'none' for t in eligible),
                 retrieval=sum(t['retrieved'] for t in eligible),lookups=sum(t['lookups'] for t in eligible),
                 answer_by_family={},direct_exact=sum(x['exact'] for x in read(src/'detail.json')))
    selected=[(next(x for x in t['branches'] if x['source']==t['selected'])['probability'],h)
              for t,h in zip(traces,read(src/'ACA.json')['hits']) if t.get('selected')]
    results['answer_proxy']=dict(count=len(selected),correct=sum(y for _,y in selected),
          brier=float(np.mean([(p-y)**2 for p,y in selected])))
    print(results,report['selected'],flush=True)
    steps=read(src/'experience.json')['stages']
    require(all(len(x['selection'])==256 for x in steps.values()))
    results['switches']={n:sum(u!=v for u,v in zip(r['selection'],steps['0']['selection'])) for n,r in steps.items()}
    profile(db)
    course(db)
    pair=models()
    parent=previous(engine)
    for name,items,old,f in [('retained',panel19()['rows'],'full','retained'),('integrated',locked(),'integrated','integrated')]:
        arms={}
        lines=[x['prompt'] for x in items]
        for mode in ('ALI','vocab','rules','confidence','ACA'):
            r=Runtime(parent,pair,db,binding=mode=='ALI') if mode in ('ALI','vocab') else Arbitration(parent,pair,db,mode=mode)
            start=metrics()
            label=name+'-'+mode
            score(out,label,items,r.batch(lines),start)
            arms[mode]=read(out/(label+'.json'))['hits']
            save(out,'trace-'+label,r.traces)
        require(arms['ALI']==read(folder(58218)/(old+'.json'))['hits'])
        y=arms['ACA']
        audit=dict(correct=sum(y),vs={k:contrast(y,v) for k,v in arms.items()},
            versus_trained=contrast(y,read(src/(f+'.json'))['hits']),
            graph_change=sum(t.get('graph_changed',False) for t in r.traces),
            choices=Counter(t.get('selected') or t['reason'] for t in r.traces),
            groups={g:[sum(s for s,x in zip(y,items) if x['group']==g),sum(x['group']==g for x in items)]
                    for g in sorted({x['group'] for x in items})})
        results['answer_by_family'][name]=audit
        print(name,audit,flush=True)
    save(out,'audit',results)
    require(identities()==cfg['pins'])

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        engine=instance()
        try:
            audit(out,folder(int(sys.argv[1])),engine,db)
        finally:
            db.close()
            engine.close()
