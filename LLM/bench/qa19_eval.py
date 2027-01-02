"""R0019 family-paired comparisons. Pass --hermes to run the local CPU reference separately."""
from archive_paths import run_file
from qa19_learn import *
from qa18_eval import evaluate,words,profile,delta,holm,wilson,np,SemanticReader
from qa19_train import CURRICULUM
from ali_language import Session
from ard_reason import separate
FORMS={k:[set(words(s)) for s in v.split('|')] for k,v in CURRICULUM.items()}

# ------------------------=
# FUNC: overlap
# DESC: Replace only learned predicate ranking using the same development vocabulary.
# ------------------=
def overlap(span):
    q=set(words(span))
    scores={k:max(len(q&s)/max(1,len(q|s)) for s in choices) for k,choices in FORMS.items()}
    return sorted(scores.items(),key=lambda x:-x[1])[:3]

# ------------------------=
# FUNC: simulate
# DESC: Exercise turn boundaries with independent ephemeral contexts for each item.
# ------------------=
def simulate(r,rows):
    traces=[]
    for row in rows:
        r.session=Session(r)
        turns=row['turns']
        for text in turns[:-1]:
            r.decide(text,ongoing=True)
        suffix=row['prompt'][len(' '.join(turns)):]
        traces.append(r.decide(turns[-1]+suffix,ongoing=True)[2])
    return traces

# ------------------------=
# FUNC: run19
# DESC: Keep exposure, route interventions and previously sealed tasks separate.
# ------------------=
def run19(out,base,db,reference):
    data=panel19()
    rows=data['rows']
    parent=previous(base)
    pair=models()
    lines=[r['prompt'] for r in rows]
    spec=read()['versions']['0.11.0']
    bank,m=paths(spec)
    scores={'Hermes':read(folder(reference)/'Hermes.json')}
    require(scores['Hermes']['items']==seal(rows))
    start=metrics()
    score(out,'native',rows,probe([BIN/'assess',run_file(m),bank/'core.bin',spec['bank']],'binary',lines,1),start)
    scores['native']=read(out/'native.json')
    profile(db)
    legacy=SemanticReader(parent,pair,db)
    start=metrics()
    score(out,'M4',rows,legacy.batch(lines),start)
    scores['M4']=read(out/'M4.json')
    course(db)
    dialogue={}
    for name,kw in [('grammar',dict(control=literal)),('overlap',dict(control=overlap)),('vocab',dict(binding=False)),
          ('binding',dict(vocabulary=False)),('no_context',dict(memory=False)),('no_experience',{}),
          ('seed791',dict(seed=791)),('seed913',dict(seed=913)),('full',{})]:
        r=Runtime(parent,pair,None if name in ('no_experience','grammar','overlap','binding') else db,**kw)
        start=metrics()
        values=r.batch(lines)
        score(out,name,rows,values,start)
        scores[name]=read(out/(name+'.json'))
        save(out,'trace-'+name,r.traces)
        trials=simulate(r,rows)
        dialogue[name]=[int(t['final']*(2*row['label']-1)>0) for t,row in zip(trials,rows)]
        save(out,'turns-'+name,trials)
    confusion=Counter()
    for q,y in data['clarify']:
        _,v,t=r.decide(q)
        confusion[str(int(y))+str(int(t['route']=='clarify'))]+=1
    effects=holm({k:delta(scores['full']['hits'],v['hits'],8) for k,v in scores.items() if k!='full'})
    groups={g:{k:sum(h for h,row in zip(v['hits'],rows) if row['group']==g) for k,v in scores.items()}
            for g in sorted(set(row['group'] for row in rows))}
    save(out,'report',dict(dialogue={k:sum(x) for k,x in dialogue.items()},effects=effects,groups=groups,
         arms={k:[sum(v['hits']),v['cpu'],v['rss']] for k,v in scores.items()},clarify=confusion))
    old=locked()
    start=metrics()
    res=evaluate(r,old)
    save(out,'legacy_details',res)
    arms={}
    for key in ('direct','integrated'):
        if key=='direct':
            values=[x['vote'] for x in res]
        else:
            start=metrics()
            values=r.batch([row['prompt'] for row in old])
        score(out,key,old,values,start)
        hits=read(out/(key+'.json'))['hits']
        arms[key]={g:[sum(h for row,h in zip(old,hits) if row['group']==g),sum(row['group']==g for row in old)]
                   for g in sorted({row['group'] for row in old})}
    stats={key:np.sum([x[key] for x in res],axis=0).tolist() for key in ('entities','roles','relations')}
    stats.update(refs=sum(x['references'] for x in res),exact=sum(x['exact'] for x in res))
    save(out,'comparison',dict(stats=stats,groups=arms))
    require(identities()==read(folder(55768)/'lock.json')['pins'] and len(res)==320 and sum(confusion.values())==96)

if __name__=='__main__':
    out=output()
    if sys.argv[1]=='--hermes':
        rows=panel19()['rows']
        require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
        start=metrics()
        raw=forward([r['prompt'] for r in rows])
        score(out,'Hermes',rows,[a-b for a,b,*_ in raw],start)
    else:
        with tempfile.TemporaryDirectory(dir=out) as root:
            engine=instance()
            db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
            try:
                run19(out,engine,db,int(sys.argv[1]))
            finally:
                engine.close()
                db.close()
