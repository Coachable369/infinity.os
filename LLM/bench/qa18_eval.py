"""Frozen inference tests. Only the oracle has access to gold representations."""
import time,tempfile,secrets
import numpy as np
from qa18_base import *
from qa17_eval import profile,Store,RIGHTS,words
from qa14_statistics import delta,holm,wilson
from qa18_fit import DATA
from nsg_reader import SemanticReader,models
from ard import Scene,Edge
from ard_reason import infer,choose,separate

PHRASES={k:[set(words(s)) for s in forms.split('|')] for k,forms in DATA.items()}

# ------------------------=
# FUNC: grammar
# DESC: Run a matched symbolic control over exactly the same training lexicon.
# ------------------=
def grammar(span):
    query=set(words(span))
    scores={k:max(len(query&s)/max(1,len(query|s)) for s in forms) for k,forms in PHRASES.items()}
    return sorted(scores.items(),key=lambda x:-x[1])[:3]

# ------------------------=
# FUNC: oracle
# DESC: Supply true edges and query to the ordinary inference mechanism without the label.
# ------------------=
def oracle(row):
    g=Scene(edges=[Edge(*e) for e in row['edges']],query=Edge(*row['query']))
    v=infer(g)
    if v.state=='unknown':
        v.state='insufficient'
    return choose(*separate(row['prompt']),v)

# ------------------------=
# FUNC: counts
# DESC: Count exact typed matches for micro precision and recall.
# ------------------=
def counts(a,b):
    return [len(a&b),len(a),len(b)]

# ------------------------=
# FUNC: roles
# DESC: Score agent and patient assignments independently of relation classification.
# ------------------=
def roles(edges):
    return {(i,e[i]) for e in edges for i in (0,2)}

# ------------------------=
# FUNC: evaluate
# DESC: Separate inference from measurement, preserving raw mistakes and uncertainty.
# ------------------=
def evaluate(reader,items):
    results=[]
    for row in items:
        t=time.perf_counter_ns()
        d,v,_=list(reader.dialogue(row['turns']))[-1]
        vote=choose(*separate(row['prompt']),v)
        ms=(time.perf_counter_ns()-t)/1e6
        edges={(e.source,e.kind,e.target) for e in d.scene.edges if not e.negative}
        target=set(map(tuple,row['edges']))
        predicted=set(d.mentions)
        if d.scene.query:
            predicted.update([d.scene.query.source,d.scene.query.target])
        results.append(dict(vote=vote,ms=ms,stats=v.stats,state=v.state,entities=counts(predicted,set(row['entities'])),
             roles=counts(roles(edges),roles(target)),relations=counts(edges,target),
             exact=int(edges==target),references=int(bool(d.refs) and d.refs[-1][1]==row['ref']),
             edges=sorted(edges),refs=d.refs,query=None if not d.scene.query else
             [d.scene.query.source,d.scene.query.kind,d.scene.query.target],gaps=d.scene.gaps))
    return results

# ------------------------=
# FUNC: main
# DESC: Archive item-level traces and family-clustered effects across both locked scopes.
# ------------------=
def main(out,engine,db):
    items=locked()
    lock=read(folder(52918)/'lock.json')
    require(identities()==lock['pins'])
    pair=models()
    parent=previous(engine)
    profile(db)
    arms={}
    for k in ['native','M3','literal','overlap','Hermes']:
        arms[k]=read(folder(52929 if k=='Hermes' else 52930)/(k+'.json'))
        require(arms[k]['items']==seal(items))
    start=metrics()
    score(out,'oracle',items,[oracle(r) for r in items],start)
    arms['oracle']=read(out/'oracle.json')
    details={}
    for name,kw in [('grammar',dict(control=grammar)),('alone',dict(alone=True,memory=False)),
                 ('no_memory',dict(memory=False)),('no_bridge',dict(bridges=False)),('no_experience',{}),('full',{})]:
        reader=SemanticReader(parent,pair,None if name in ('no_experience','alone','grammar') else db,**kw)
        start=metrics()
        results=evaluate(reader,items)
        score(out,name,items,[r['vote'] for r in results],start)
        arms[name]=read(out/(name+'.json'))
        save(out,name+'-details',results)
        summary={}
        for key in ('entities','roles','relations'):
            a,b,c=map(int,np.sum([r[key] for r in results],axis=0))
            summary[key]=[a,b,c,2*a/max(1,b+c)]
        summary.update(latency=np.quantile([r['ms'] for r in results],[.5,.95]).tolist(),
            calls=reader.invoked,exact=sum(r['exact'] for r in results),references=sum(r['references'] for r in results),
            states=dict(Counter(r['state'] for r in results)),**{k:sum(r['stats'].get(k,0) for r in results)
            for k in ('cycles','experience')},**{k:sum(len(r['stats'].get(k,[])) for r in results)
            for k in ('specialists','bridges')})
        details[name]=summary
    reader=SemanticReader(parent,pair,db)
    start=metrics()
    score(out,'batch',items,reader.batch([r['prompt'] for r in items]),start)
    arms['batch']=read(out/'batch.json')
    effects={}
    groups={}
    for scope in lock['primary']+sorted(set(r['group'] for r in items)):
        subset=[i for i,r in enumerate(items) if r['group'] in scope.split('+')]
        scores={k:[a['hits'][j] for j in subset] for k,a in arms.items()}
        groups[scope]={k:sum(s) for k,s in scores.items()}
        groups[scope]['n']=len(subset)
        if scope in lock['primary']:
            for k in lock['contrasts']:
                effects[scope+'-'+k]=delta(scores['full'],scores[k],8)
    save(out,'report',dict(arms={k:[sum(a['hits']),a['cpu'],a['rss']] for k,a in arms.items()},
        groups=groups,details=details,effects=holm(effects),batch_invocations=reader.invoked))
    require(len(effects)==22 and all(len(x['hits'])==320 for x in arms.values()))

if __name__=='__main__':
    out=output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        engine=instance()
        db=Store(root,'ard',secrets.token_bytes(32),RIGHTS)
        try:
            main(out,engine,db)
        finally:
            engine.close()
            db.close()
