"""Primary ARD evaluation. No answers are available to the language reader. The oracle is evaluator-only."""
import time
import secrets
import tempfile
from collections import Counter,defaultdict
from dataclasses import asdict
from functools import partial
import numpy as np
from qa17_ref import frozen,folder,read,output,save,require,metrics,seal,instance,load
from qa14_statistics import delta,holm,wilson
from qa17_train import CORPUS
from ard import Scene,Edge,literal,words
from ard_reader import Discovery,trained
from ard_reason import infer,separate,choose
from ard_structure import paths
from ard_model import bridge
from ard_memory import propose
from dam import Store,RIGHTS
from dam_learning import Learner,attest,observation
from cag_route import GroundedIndex


# ------------------------=
# FUNC: oracle
# DESC: Expose only reference relationships or readings to the downstream control, never a test outcome.
# ------------------=
def oracle(row):
    if row['group']=='composition':
        return Scene(edges=[Edge(*e) for e in row['edges']],query=Edge(*row['query']))
    if row['group']=='prediction':
        return Scene(samples=list(map(tuple,row['rows'])),probe=tuple(row['probe']),variables=tuple(row['variables']))
    situation = row['family']
    e = Edge('x','causes','y')
    if situation in ('association','coincidence'):
        return Scene(edges=[Edge('x','association','y')],query=e)
    if situation in ('enabled','unmet'):
        return Scene(edges=[Edge('x','causes','y',requires=(('z',True),))],facts={'z':situation=='enabled'},query=e)
    if situation=='contradiction':
        return Scene(edges=[e,Edge('x','causes','y',negative=True)],query=e)
    return Scene(edges=[e],query=e)


# ------------------------=
# FUNC: nearest
# DESC: Non-parametric word overlap control with access to the same generic development phrases.
# ------------------=
def nearest(span):
    x = set(words(span))
    scores = {}
    for k,v in CORPUS.items():
        scores[k] = max(len(x&t)/max(1,len(x|t)) for t in (set(words(s)) for s in v.split('|')))
    return sorted(scores.items(),key=lambda pair:-pair[1])[:3]


# ------------------------=
# FUNC: profile
# DESC: Authorize only distinct development relations, without test examples, entity names or choice targets.
# ------------------=
def profile(db):
    k = secrets.token_bytes(32)
    learner = Learner(db,{'verified':k},lambda a,b:len(b)<=256)
    data = [propose(s,k0,True,'dev'+str(i)) for i,(s,k0) in enumerate(
        (s,k0) for k0,v in CORPUS.items() for s in v.split('|'))]
    for rev,i in enumerate(range(0,len(data),100)):
        batch = data[i:i+100]
        learner.learn(rev,batch,attest(k,'ard',rev,batch))


# ------------------------=
# FUNC: run
# DESC: Compare all arms on identical inputs and record per-item timings and typed predictions.
# ------------------=
def run(out,engine,db):
    items,_ = frozen()
    model = trained(folder(48914)/'projection.bin')
    compose = bridge(folder(48978)/'bridge.bin')
    readers = dict(rules=Discovery(engine,literal),overlap=Discovery(engine,nearest),
                   learned=Discovery(engine,model,verify=False,reviewing=False,composition=compose),
                   noMemory=Discovery(engine,model,composition=compose),
                   full=Discovery(engine,model,db,composition=compose),oracle=None)
    results = {}
    for k,n in [('native',48564),('M2',48564),('symbolic',48564),('Hermes',48562)]:
        data = read(folder(n)/(k+'.json'))
        require(data['items']==seal(items))
        results[k] = data
    records = {name:[] for name in readers}
    rng = np.random.default_rng(55129)
    for row in items:
        for name in rng.permutation(list(readers)).tolist():
            reader = readers[name]
            t,c = time.perf_counter_ns(),time.process_time_ns()
            if reader is None:
                scene = oracle(row)
                v = infer(scene)
                vote = choose(*separate(row['prompt']),v)
            else:
                scene,v,vote = reader.examine(row['prompt'])
            wall,cpu = (time.perf_counter_ns()-t)/1e6,(time.process_time_ns()-c)/1e6
            entry = dict(vote=vote,state=v.state,wall=wall,cpu=cpu,stats=v.stats,gaps=len(scene.gaps))
            if row['group']=='composition':
                truth = set(map(tuple,row['edges']))
                pred = {(e.source,e.kind,e.target) for e in scene.edges if not e.negative}
                entry.update(tp=len(truth&pred),fp=len(pred-truth),fn=len(truth-pred),exact=pred==truth,
                             missing=sorted(truth-pred),extra=sorted(pred-truth))
                # An independent reachability comparison, including nonadjacent endpoints only.
                endpoints = {(a,b) for a,_,b in truth}
                for _ in range(5):
                    endpoints |= {(a,d) for a,b in endpoints for c,d in endpoints if b==c}
                hidden = {(a,row['query'][1],b) for a,b in endpoints}-truth
                material = compose.expand(scene) if reader and reader.composition else scene
                closure = set(paths(material,compose=not reader or reader.composition is None)[0])
                proposed = closure-pred
                entry.update(implied=[len(hidden&proposed),len(proposed-hidden),len(hidden-proposed)])
            if row['group']=='prediction':
                entry['law'] = bool(v.law and all(v.law.predict((x,y))==z for x,y,z in row['tests']))
                entry['measurements'] = list(map(list,scene.samples))==row['rows'] and list(scene.probe)==row['probe']
            records[name].append(entry)
    save(out,'traces',records)
    for key,rows in records.items():
        values = [a['vote'] for a in rows]
        hits = [int(v*(2*r['label']-1)>0) for r,v in zip(items,values,strict=True)]
        results[key] = dict(hits=hits,values=values,cpu=sum(t['cpu'] for t in rows)/1000)
    save(out,'arms',results)
    save(out,'cost',dict(rss=metrics()[2:],memory=readers['full'].rank.used))
    return items,records,results


# ------------------------=
# FUNC: summarize
# DESC: Compare paired family blocks, inspect calibration errors and retain the primary family-wise tests.
# ------------------=
def summarize(out,items,records,data):
    summary,tests = {},{}
    for name,d in data.items():
        groups = defaultdict(list)
        for r,y in zip(items,d['hits'],strict=True):
            groups[r['group']].append(y)
            groups['total'].append(y)
            if r.get('valid')==0:
                groups['invalid'].append(y)
        summary[name] = dict(scores={k:sum(v) for k,v in groups.items()},n=sum(v!=0 for v in d['values']),
                             cpu=d['cpu'],interval=wilson(sum(d['hits']),len(items)))
        if name in records:
            rows = records[name]
            counts = [sum(r.get(k,0) for r in rows) for k in ('tp','fp','fn')]
            implied = np.sum([r['implied'] for r in rows if 'implied' in r],axis=0).tolist()
            summary[name].update(edges=counts,implicit=implied,counts={k:sum(int(r.get(k,0)) for r in rows)
                        for k in ('exact','law','measurements','gaps')},
                        ms=np.quantile([r['wall'] for r in rows],[.5,.95]).tolist(),
                        active=np.mean([[len(r['stats'].get('specialists',[])),r['stats'].get('cycles',0),
                                         len(r['stats'].get('bridges',[]))] for r in rows],axis=0).tolist())
        print(name,summary[name]['scores'],summary[name].get('implicit'),flush=True)
    for key in ('M2','rules','overlap','learned','noMemory','Hermes','oracle'):
        for count in (96,len(items)):
            tests[key+str(count)] = delta(data['full']['hits'][:count],data[key]['hits'][:count],8)
    save(out,'summary',dict(arms=summary,tests=holm(tests)))


# ------------------------=
# FUNC: clean
# DESC: Retain both directions and all original pairs while eliminating repeated keys inside each junction.
# ------------------=
def clean(out):
    _,groups = frozen()
    model = load()
    stat = {}
    for mode in ('full','ranked','strict','dictionary'):
        counts = Counter()
        for direction in (0,1):
            with tempfile.TemporaryDirectory(dir=out) as root:
                db = Store(root,'clean',secrets.token_bytes(32),RIGHTS)
                k = secrets.token_bytes(32)
                learner = Learner(db,{'verified':k},lambda x,y:len(y)<=300)
                try:
                    rows = [(i,j,p) for i,g in enumerate(groups) for j,p in enumerate(g)]
                    events = [observation('r:group'+str(i),'s:'+str(j),'language','semantic',(p[direction],),
                              True,'clean'+str(n)) for n,(i,j,p) in enumerate(rows)]
                    for rev,pos in enumerate(range(0,len(events),120)):
                        batch = events[pos:pos+120]
                        learner.learn(rev,batch,attest(k,'clean',rev,batch))
                    index = GroundedIndex(db,model,mode)
                    for i,j,p in rows:
                        choices = index.query('language',(p[1-direction],)).biases('r:group'+str(i))
                        best = max(choices,key=choices.get,default=None)
                        counts['tp' if best=='s:'+str(j) else 'empty' if best is None else 'wrong'] += 1
                finally:
                    db.close()
        stat[mode] = dict(counts)
    print('clean',stat)
    save(out,'clean',stat)


if __name__=='__main__':
    out = output()
    with tempfile.TemporaryDirectory(dir=out) as root:
        db = Store(root,'ard',secrets.token_bytes(32),RIGHTS)
        base = instance()
        try:
            profile(db)
            summarize(out,*run(out,base,db))
        finally:
            base.close()
            db.close()
    clean(out)
