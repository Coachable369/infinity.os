"""Matched R0020 interventions. All answer selection oracles remain here, outside runtime."""
from archive_paths import run_file
from qa20_base import *
from qa20_fit import development
from aca_reader import Arbitration
from aca_memory import feedback
from aca_graph import Branches,Language,SOURCES,choose,infer
from ard import Scene,Edge
from qa14_statistics import delta,holm
from qa19_learn import teach

# ------------------------=
# FUNC: oracle20
# DESC: Supply only intended graph and query to the independently bounded inference engine.
# ------------------=
def oracle20(row):
    scene=Scene(edges=[Edge(*e) for e in row['edges']],query=Edge(*row['query']))
    v=infer(scene,extra_ordered=Language.ordered)
    if v.state=='unknown':
        v.state='insufficient'
    return choose(*separate(row['prompt']),v)

# ------------------------=
# FUNC: collect
# DESC: Create signed intervention proposals solely from independently checkable development graphs.
# ------------------=
def collect(pair):
    engine=Branches(Language(pair),pair)
    pool=[]
    for held,q,fact,goal in development():
        if held:
            continue
        for c in engine.candidates(q):
            if not c.viable:
                continue
            sc=c.discourse.scene
            ok=bool(sc.query and (sc.query.source,sc.query.kind,sc.query.target)==goal
                   and any((e.source,e.kind,e.target)==fact for e in sc.edges))
            pool.append((c,ok))
    return pool

# ------------------------=
# FUNC: observations
# DESC: Measure calibration for graph correctness separately from decision accuracy.
# ------------------=
def observations(rows,traces):
    bins={}
    for row,t in zip(rows,traces,strict=True):
        for b in t.get('branches',[]):
            q=b['query']
            predicted={(e['source'],e['kind'],e['target']) for e in b['edges'] if not e['negative']}
            exact=int(bool(q and [q['source'],q['kind'],q['target']]==[x.lower() for x in row["query"]]
                          and predicted=={tuple(x.lower() for x in edge) for edge in row["edges"]}))
            for name in [b['source']]+(['selected'] if b['source']==t['selected'] else []):
                bins.setdefault(name,[]).append((b['probability'],exact))
    report={}
    for k,pts in bins.items():
        p,y=np.asarray(pts).T
        levels=[]
        for i in range(10):
            ix=(p*10).astype(int)==i
            if ix.any():
                levels.append([i,int(ix.sum()),float(p[ix].mean()),float(y[ix].mean())])
        report[k]=dict(n=len(pts),brier=float(np.mean((p-y)**2)),reliability=levels,
              coverage=[[cut,int((p>=cut).sum()),int(y[p>=cut].sum())] for cut in (0,.5,.75,.9,.95)])
    return report

# ------------------------=
# FUNC: study
# DESC: Separate the learning sequence, interventions and controls while retaining a single prior.
# ------------------=
def study(out,base,db,href,dbroot):
    cfg,rows=panel20()
    pair=models()
    parent=previous(base)
    lines=[row['prompt'] for row in rows]
    arms={'Hermes':read(folder(href)/'Hermes.json')}
    require(arms['Hermes']['items']==seal(rows))
    spec=read()['versions']['0.11.0']
    bank,m=paths(spec)
    start=metrics()
    score(out,'native',rows,probe([BIN/'assess',run_file(m),bank/'core.bin',spec['bank']],'binary',lines,1),start)
    start=metrics()
    score(out,'oracle',rows,[oracle20(row) for row in rows],start)
    for name in ('native','oracle'):
        arms[name]=read(out/(name+'.json'))
    profile(db)
    course(db)
    key=secrets.token_bytes(32)
    cases=collect(pair)
    stages={}
    last=0
    print('verified development pool',len(cases),sum(y for _,y in cases),flush=True)
    for n in (0,10,100,1000,10000):
        start=metrics()
        events=[feedback(*cases[i%len(cases)],'arbitration'+str(i)) for i in range(last,n)]
        teach(db,key,events)
        learn=metrics()[1]-start[1]
        last=n
        r=Arbitration(parent,pair,db)
        start=metrics()
        vals=r.batch(lines)
        name='stage'+str(n)
        score(out,name,rows,vals,start)
        hits=read(out/(name+'.json'))['hits']
        stages[n]=dict(learn=learn,correct=sum(hits),bytes=sum(p.stat().st_size for p in Path(dbroot).glob('*') if p.is_file()),
            active=sum(any(b['credit'] for b in t.get('branches',[])) for t in r.traces),
            selection=[t.get('selected') for t in r.traces],records=len(db.snapshot()[2]))
        save(out,'curve'+str(n),stages[n])
    save(out,'experience',dict(stages=stages,unique_development_candidates=len(cases)))
    for name in cfg['arms']:
        if name in ('ALI','vocab'):
            r=Runtime(parent,pair,db,binding=name=='ALI')
        else:
            r=Arbitration(parent,pair,db,mode=name)
        start=metrics()
        vals=r.batch(lines)
        score(out,name,rows,vals,start)
        save(out,'trace-'+name,r.traces)
        arms[name]=read(out/(name+'.json'))
    require(arms['ACA']['values']==read(out/'stage10000.json')['values'])
    traces=r.traces
    save(out,'calibration',observations(rows,traces))
    effects=holm({k:delta(arms['ACA']['hits'],arms[k]['hits'],8) for k in cfg['primary']})
    group={g:{k:sum(h for h,row in zip(a['hits'],rows) if row['group']==g) for k,a in arms.items()}
              for g in sorted({row['group'] for row in rows})}
    group['all']={k:sum(a['hits']) for k,a in arms.items()}
    best=max(('ALI','vocab','NSG','dictionary'),key=lambda k:group['all'][k])
    ceiling=[max(a['hits'][i] for k,a in arms.items() if k in ('ALI','vocab','NSG','dictionary')) for i in range(len(rows))]
    # Compute an additional pool ceiling for graphs actually generated, including synthesized alternatives.
    reachable=[]
    conflicts=[]
    for row,t in zip(rows,traces):
        votes=set()
        for b in t.get('branches',[]):
            if not b['valid']:
                continue
            if b['state'] in ('supported','refuted','insufficient'):
                yes=b['state']=='supported'
                if b['state']!='insufficient' and b['query'] and b['query']['negative']:
                    yes=not yes
                votes.add(1 if (separate(row['prompt'])[1][0]=='yes')==yes else -1)
        if t['prior']:
            votes.add(1 if t['prior']>0 else -1)
        conflicts.append(len(votes)>1)
        reachable.append(int((2*row['label']-1) in votes))
    causal={}
    for k in ('ALI','vocab','no_memory','no_bridge','rules'):
        b=read(out/('trace-'+k+'.json'))
        causal[k]=dict(**{field:sum(x[field]!=y[field] for x,y in zip(traces,b))
                    for field in ('final','specialists','bridges','retrieved')},
                    gain=sum(x>y for x,y in zip(arms['ACA']['hits'],arms[k]['hits'])),
                    loss=sum(x<y for x,y in zip(arms['ACA']['hits'],arms[k]['hits'])))
    save(out,'study',dict(groups=group,best=best,effects=effects,causal=causal,fixed_oracle=sum(ceiling),
        pool_oracle=sum(reachable),disputed=sum(conflicts),resolved=sum(h for h,b in zip(arms['ACA']['hits'],conflicts) if b),
        generated=sum(len(t.get('branches',[])) for t in traces),invoked=sum(t['called'] for t in traces),
        graph_changed=sum(t.get('graph_changed',False) for t in traces),answered=sum(t['changed'] for t in traces),
        experts=sum(len(t['specialists']) for t in traces),cycles=sum(t['cycles'] for t in traces)))
    turns=simulate(r,[row for row in rows if row['group']=='reference'])
    reference=[row for row in rows if row['group']=='reference']
    save(out,'continuity',dict(correct=sum(t['final']*(2*y['label']-1)>0 for t,y in zip(turns,reference)),
                              n=len(turns),trace=turns))
    for label,items in [('retained',panel19()['rows']),('integrated',locked())]:
        start=metrics()
        score(out,label,items,r.batch([row['prompt'] for row in items]),start)
    res=evaluate(r,locked())
    save(out,'detail',res)
    stats={k:np.sum([row[k] for row in res],axis=0).tolist() for k in ('entities','roles','relations')}
    stats['references']=sum(row['references'] for row in res)
    stats['direct']={g:sum(x['vote']*(2*y['label']-1)>0 for x,y in zip(res,locked()) if y['group']==g)
                    for g in sorted({y['group'] for y in locked()})}
    save(out,'metrics',stats)
    print(stats,flush=True)
    require(identities()==cfg['pins'] and len(arms)==13)

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as dbroot:
        engine=instance()
        db=Store(dbroot,'ard',secrets.token_bytes(32),RIGHTS)
        try:
            study(out,engine,db,int(sys.argv[1]),dbroot)
        finally:
            db.close()
            engine.close()
