"""Independent retention, interference and out-of-family program design checks."""
from itertools import permutations
import json
import os
from pathlib import Path
import random
import secrets
import tempfile
from dam_study import (ARMS, BUDGET, COUNTS, DEST, ROOT, Index, Learner, RIGHTS, Store,
                       advance, digest, guard, observation, paired, read, solve, stream)
from fit_pathways import SOURCE
from pathways import OPS, Problem, execute, foundation
from acf.graph import canonical


# ------------------------=
# FUNC: protect
# DESC: Require every established semantic binding to survive consolidation unchanged.
# ------------------=
def protect(old,new):
    return {m for m in old if m.kind=='semantic'} <= set(new)


# ------------------------=
# FUNC: interference
# DESC: Insert unrelated learned decisions at the same junction, interleaving successes and failures.
# ------------------=
def interference():
    for i in range(10000):
        j = i%1000
        yield [observation('r:lookup','c:other'+str(j),'recall','procedural',('item'+str(j),),
                           j%3!=0,'unrelated'+str(i))]


# ------------------------=
# FUNC: recalled
# DESC: Measure top-one recall without supplying the binding values to retrieval.
# ------------------=
def recalled(store):
    idx = Index(store)
    hits = 0
    for j in range(32):
        scores = idx.query('recall',('binding'+str(j),)).biases('r:lookup')
        hits += bool(scores) and max(scores,key=scores.get)=='c:label'+str(j)
    return hits


# ------------------------=
# FUNC: retention
# DESC: Close and reopen isolated profiles at each checkpoint and measure interference and leakage.
# ------------------=
def retention(root):
    key,secret = secrets.token_bytes(32),secrets.token_bytes(32)
    store = Store(root,'first',secret,RIGHTS)
    control = Store(root,'second',secret)
    record = {}
    try:
        if recalled(store):
            raise ValueError('contaminated recall')
        events = ([observation('r:lookup','c:label'+str(j),'recall','semantic',('binding'+str(j),),
                               True,'original'+str(i))] for i in range(96) for j in [i%32])
        advance(Learner(store,{'verified':key},protect),key,events,96)
        previous,events = 0,interference()
        for n in COUNTS:
            train = advance(Learner(store,{'verified':key},protect),key,events,n-previous)
            previous = n
            store.close()
            store = Store(root,'first',secret,RIGHTS)
            result = record[n] = dict(top1=recalled(store),other=recalled(control),train=train,
                                      rows=len(store.snapshot()[2]),storage=sum(p.stat().st_size for p in Path(root).iterdir()))
            if result['top1']!=32 or result['other'] or control.snapshot()!=(0,0,()):
                raise ValueError('retention or privacy failure')
        return record
    finally:
        store.close()
        control.close()


# ------------------------=
# FUNC: designs
# DESC: Select new operator combinations and hold back eight independent constraints for each design.
# ------------------=
def designs(seed):
    rng = random.Random(seed)
    groups = [set(ops.split()) for _,ops in SOURCE.values()]
    candidates = [p for p in permutations(OPS,3) if not any(set(p)<=g for g in groups)]
    rng.shuffle(candidates)
    # Distinct functions on a common witness set. Exclude designs reducible to one or two steps.
    probes = [tuple(rng.randint(-30,30) for _ in range(8)) for _ in range(11)]
    seen = {tuple(execute(p,x) for x in probes) for k in (0,1,2) for p in permutations(OPS,k)}
    for path in candidates:
        outputs = tuple(execute(path,x) for x in probes)
        if outputs in seen:
            continue
        seen.add(outputs)
        pairs = tuple(zip(probes,outputs))
        yield Problem('design',('design','constraints'),pairs[:3],probes[3]),pairs[3:]


# ------------------------=
# FUNC: synthesis
# DESC: Verify executable proposed programs on every hidden probe without requiring a particular route.
# ------------------=
def synthesis(root,seed,trials):
    key = secrets.token_bytes(32)
    store = Store(root,'design',secrets.token_bytes(32),RIGHTS)
    try:
        events = stream(seed)
        learner = Learner(store,{'verified':key},guard)
        previous = 0
        table = {}
        for n in COUNTS:
            advance(learner,key,events,n-previous)
            previous = n
            idx = Index(store)
            prior = foundation()
            scores = table[n] = {}
            for arm in ARMS:
                hits = []
                for task,hidden in trials:
                    decision = solve(task,idx if arm in ('DAM','combined') else None,
                                     prior if arm in ('CPP','combined') else None,BUDGET)
                    hits.append(int(bool(decision.path) and all(execute(decision.path,x)==y
                                                                for x,y in task.examples+hidden)))
                scores[arm] = dict(correct=sum(hits),hits=hits)
            scores['paired'] = {a:paired(scores['combined']['hits'],scores[a]['hits']) for a in ARMS[:-1]}
        return table
    finally:
        store.close()


# ------------------------=
# FUNC: audit
# DESC: Treat structured families as paired units, separately evaluating retention and program design.
# ------------------=
def audit():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    seed = read(DEST/'panel.json')['seed']
    gen = designs(seed+991)
    trials = [next(gen) for _ in range(64)]
    spec = dict(build=out.name,code=digest(Path(__file__)),study=digest(DEST/'study.json'),
                tasks=[(vars(t),tests) for t,tests in trials])
    (out/'lock.json').write_bytes(canonical(spec))
    result = dict(build=out.name,code=spec['code'],study=spec['study'],lock=digest(out/'lock.json'),
                  design_n=len(trials),recall_n=32,promoted=False)
    ops = read(DEST/'study.json')['curves']['operators']['10000']
    keys = sorted(ops['ACF']['faculty'])
    counts = {a:[ops[a]['faculty'][k] for k in keys] for a in ARMS}
    result['by_family'] = {a:paired(counts['combined'],counts[a]) for a in ARMS[:-1]}
    with tempfile.TemporaryDirectory(dir=out) as temp:
        result['retention'] = retention(temp)
        result['synthesis'] = synthesis(temp,seed,trials)
    (out/'retention.json').write_text(json.dumps(result,indent=2)+'\n')
    print(out,result['by_family'])
    for n in COUNTS:
        print(n,result['retention'][n]['top1'],[result['synthesis'][n][a]['correct'] for a in ARMS])

if __name__=='__main__':
    audit()
