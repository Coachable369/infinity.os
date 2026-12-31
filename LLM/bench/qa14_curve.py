"""Disjoint interventions with independent vector answers. Never train on the checkpoint inputs."""
import itertools
import random
import secrets
import hashlib
from dataclasses import asdict,replace
from qa14_base import output,save,instance,require,resource,time,canonical
from dam_study import Index,Store,RIGHTS,Learner,guard,advance,proposed,COUNTS
from guarded import recover,LIMITS
from adaptive import solve
from pathways import Problem,OPS,execute
from fit_pathways import SOURCE
from acf_route_check import paired
import numpy as np

SEED = 80419071043
N = 32
POOL = ('reverse','rotate','reflect','double','add','subtract','flip','sort','difference','prefix','maximum')
FAMILIES = ('same','transfer','remix','unseen4')


# ------------------------=
# FUNC: oracle
# DESC: Use an independent array implementation for both training outcomes and withheld answers.
# ------------------=
def oracle(path,x):
    a = np.asarray(x,dtype=np.int64)
    for k in path:
        a = {'reverse':lambda:a[::-1],'rotate':lambda:np.roll(a,-1),'reflect':lambda:-a,
             'double':lambda:2*a,'add':lambda:a+1,'subtract':lambda:a-1,'flip':lambda:a^1,
             'sort':lambda:np.sort(a),'difference':lambda:np.diff(a,prepend=0),
             'prefix':lambda:np.cumsum(a),'maximum':lambda:np.maximum(a,np.roll(a,-1))}[k]()
    return tuple(a.tolist())


# ------------------------=
# FUNC: reserve
# DESC: Withhold complete combinations and a four-stage depth beyond the source curriculum.
# ------------------=
def reserve():
    r = random.Random(SEED)
    routes = [p for p in itertools.permutations(POOL,3)
              if all(not set(p)<=set(ops.split()) for _,ops in SOURCE.values())]
    r.shuffle(routes)
    return routes[:N],routes[N:2*N],r.sample(list(itertools.permutations(POOL,4)),N)


# ------------------------=
# FUNC: panel
# DESC: Use fresh long vectors at each checkpoint and withhold seven extra counterexamples per item.
# ------------------=
def panel(n):
    rng = random.Random(SEED+1+n)
    a,b,c = reserve()
    for i in range(N):
        for group,path in zip(FAMILIES,(a[i],a[i],b[i],c[i])):
            dims = rng.randint(7,10)
            xs = [tuple(rng.randint(-23,24) for j in range(dims)) for k in range(11)]
            ys = [oracle(path,x) for x in xs]
            hints = ('code'+str(i),) if group in FAMILIES[:2] else ('new'+str(i),)
            task = Problem('factory' if group=='same' else 'signals',hints,
                           tuple(zip(xs[:3],ys[:3])),xs[3],len(path))
            yield group,task,xs[3:],ys[3:]


# ------------------------=
# FUNC: training
# DESC: Sign disjoint episodes only after independently checking each proposed computation.
# ------------------=
def training():
    r = random.Random(SEED+2)
    routes = reserve()[0]
    while True:
        for i in r.sample(range(N),N):
            x = tuple(r.randint(-10,10) for j in range(4))
            path = routes[i]
            y = oracle(path,x)
            selected = path if r.random()<.8 else tuple(r.sample(POOL,3))
            task = Problem('factory',('code'+str(i),),((x,y),),x)
            yield task,selected,execute(selected,x)==y


# ------------------------=
# FUNC: events
# DESC: Issue one unique synthetic evidence ID per verified experience.
# ------------------=
def events():
    for j,(task,route,valid) in enumerate(training()):
        yield proposed(task,route,valid,'lab'+str(j))


# ------------------------=
# FUNC: control
# DESC: Destroy either destination correspondence or junction locality in a transient index only.
# ------------------=
def control(db,mode):
    idx = Index(db)
    if mode=='random':
        perm = list(OPS)
        random.Random(SEED+500).shuffle(perm)
        mapping = dict(zip(OPS,perm))
        for k,(rows,m) in idx.rows.items():
            idx.rows[k] = tuple(replace(x,decision='p:'+mapping[x.decision[2:]]) for x in rows),m
    if mode=='central' and idx.rows:
        allrows = tuple(x for row,_ in idx.rows.values() for x in row)
        pooled = (allrows,np.vstack([m for _,m in idx.rows.values()]))
        idx.rows = {'p:'+k:pooled for k in ('start',*OPS)}
    return idx


# ------------------------=
# FUNC: infer
# DESC: Match total ceilings even for the stronger fixed-width comparator.
# ------------------=
def infer(arm,task,index,prior):
    if arm=='wide':
        return solve(task,None,None,replace(LIMITS,width=11))
    return recover(task,index,prior,LIMITS)


# ------------------------=
# FUNC: experiment
# DESC: Randomize within-item order and persist paired data, replay evidence and exposure costs.
# ------------------=
def experiment(out,db):
    panels = {n:list(panel(n)) for n in COUNTS}
    seal = lambda rows: hashlib.sha256(canonical([(g,asdict(t),x,y) for g,t,x,y in rows])).hexdigest()
    locked = {str(n):seal(rows) for n,rows in panels.items()}
    save(out,'lock',dict(seed=SEED,seals=locked,budget=asdict(LIMITS),families=FAMILIES))
    e = instance()
    key = secrets.token_bytes(32)
    learner = Learner(db,{'verified':key},guard)
    source = events()
    last = 0
    rng = random.Random(SEED+3)
    audit = []
    for n,rows in panels.items():
        training_cost = advance(learner,key,source,n-last)
        last = n
        idx = Index(db)
        arms = dict(fixed=(None,None),wide=(None,None),DAM=(idx,None),CPP=(None,e.prior),
                    release=(e.index,e.prior),full=(idx,e.prior),random=(control(db,'random'),e.prior),
                    central=(control(db,'central'),e.prior))
        hits = {k:[] for k in arms}
        stats = {k:[] for k in arms}
        replays = 0
        for j,(g,t,x,y) in enumerate(rows):
            outputs = {}
            for arm in rng.sample(list(arms),len(arms)):
                cpu,start = time.process_time_ns(),time.perf_counter_ns()
                d = infer(arm,t,*arms[arm])
                wall,used = (time.perf_counter_ns()-start)/1e6,(time.process_time_ns()-cpu)/1e6
                outputs[arm] = d
                s = d.stats
                require(s['activations']<=LIMITS.activations and s['reserved']<=LIMITS.memory and s['cycles']<=LIMITS.steps)
                good = d.value==y[0] and [execute(d.path,v) for v in x]==y
                hits[arm].append(int(good))
                stats[arm].append([wall,used,s['activations'],s['cycles'],s['depth'],len(s['memories']),s['stop']])
                if j%17==0:
                    repeat = infer(arm,t,*arms[arm])
                    require((d.trace,d.path,d.value,s['memories'])==(repeat.trace,repeat.path,repeat.value,repeat.stats['memories']))
                    replays += 1
            if hits['full'][-1] and not hits['CPP'][-1] and len(audit)<10:
                d = outputs['full']
                for at in sorted({v['at'] for v in d.stats['memories']}):
                    reduced = Index(db)
                    del reduced.rows[at]
                    test = recover(t,reduced,e.prior,LIMITS)
                    if test.value!=y[0] or [execute(test.path,v) for v in x]!=y:
                        audit.append(dict(n=n,item=j,group=g,needed=at,chosen=d.path,without=test.path,
                                          credits=[m for m in d.stats['memories'] if m['at']==at]))
                        break
        require(seal(rows)==locked[str(n)])
        total = {k:sum(v) for k,v in hits.items()}
        print(n,total,flush=True)
        save(out,'stage'+str(n),dict(hits=hits,stats=stats,total=total,training=training_cost,replays=replays,
            rss=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,records=len(db.snapshot()[2]),
            disk=sum(f.stat().st_size for f in (out/'db').iterdir()),audit=audit,
            paired={k:paired(hits['full'],v) for k,v in hits.items()}))
    e.close()


if __name__=='__main__':
    out = output()
    (out/'db').mkdir(mode=0o700)
    db = Store(out/'db','subject',secrets.token_bytes(32),RIGHTS)
    try:
        experiment(out,db)
    finally:
        db.close()
