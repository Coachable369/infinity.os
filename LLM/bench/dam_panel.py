"""Prospective causal panel and separate independently implemented vector task oracle."""
import os
import random
import secrets
import sys
from pathlib import Path

from acf_route_check import first,ROOT,OUT,draw,panel,LOCK,read,seal,normalized,digest
from acf.graph import canonical
from language12 import protocol
from pathways import Problem

DEST = ROOT/'bench/results/dam'
COUNTS = (0,10,100,1000,10000)

# ------------------------=
# FUNC: causal
# DESC: Reserve balanced, unscored premises excluding all earlier scored language and router panels.
# ------------------=
def causal(seed):
    used = {normalized(first.parse(q)[1]) for _,q,_ in first.trials()+first.new_rows()+first.causal(True)}
    for gen,lock in ((first.panel,first.LOCK),(panel,LOCK)):
        used.update(normalized(first.parse(q)[1]) for g,q,_ in gen(read(lock)['seed']) if g=='ecare-validation')
    for name in ('route','route-replica'):
        spec = read(OUT/(name+'.json'))
        if seal(draw('ecare-validation',spec['n'],spec['seed'],used))!=spec.get('test',spec.get('rows')):
            raise ValueError('prior exclusions changed')
    rng = random.Random(seed)
    items = first.table('ecare-validation').to_pylist()
    rng.shuffle(items)
    cases = []
    used.update(normalized(r['premise']) for r in first.table('ecare-train').to_pylist())
    quota = {(k,y):48 for k in ('cause','effect') for y in (0,1)}
    for r in items:
        k,y,p = r['question'],r['label'],r['premise']
        if not quota.get((k,y)) or normalized(p) in used:
            continue
        q = ' '.join(f"{p} Which is the more likely {k}? A) {r['choice1']} B) {r['choice2']} Answer A or B.".split())
        if not q.isascii() or len(q)>800 or max(len(r[w]) for w in ('choice1','choice2'))>500:
            continue
        first.parse_task(q)
        quota[k,y] -= 1
        used.add(normalized(p))
        cases.append((k,q,y))
    if any(quota.values()):
        raise ValueError(quota)
    return cases


# ------------------------=
# FUNC: oracle
# DESC: Author independent outputs using direct integer formulas without consulting the operator library.
# ------------------=
def oracle(name,x):
    right = x[1:]+x[:1]
    if name=='deduction':
        return tuple((u|v)&(v|w) for u,v,w in zip(x,right,right[1:]+right[:1]))
    if name=='induction':
        return tuple(2*sum(x[:i+1])+2*(i+1) for i in range(len(x)))
    if name=='math':
        return tuple(2*t-1 for t in x)
    if name=='spatial':
        return tuple(-v for v in reversed(right))
    if name=='physical':
        return tuple(-2*sum(x[:j]) for j in range(1,len(x)+1))
    if name=='causal':
        return tuple(max(min(x[i-1],x[i]),min(x[i],right[i])) for i in range(len(x)))[1:]+(max(min(x[-1],x[0]),min(x[0],x[1])),)
    if name=='analogy':
        return tuple(1-u for u in reversed(x))
    if name=='transfer':
        return tuple(v*2-1 for v in right)
    if name=='hypothesis':
        return tuple(2*(b-a) for a,b in zip(x,x[1:]))+(2*x[0],)
    if name=='creative':
        return tuple(sorted((max(t,0) for t in x),reverse=True))
    if name=='diagnosis':
        diffs = [max(0,v-u) for u,v in zip((0,)+x,x)]
        return tuple(max(diffs[j],diffs[(j+1)%len(x)]) for j in range(len(x)))
    if name=='verification':
        return tuple((a^1)&(b^1) for a,b in zip(x,right))
    if name=='novel':
        return tuple(sorted(abs(v) if v<0 else 0 for v in x))
    raise ValueError('unknown family')


# ------------------------=
# FUNC: structured
# DESC: Keep labels outside input, vary width and input distribution, and withhold a cross-family composition.
# ------------------=
def structured(seed):
    rng = random.Random(seed+2)
    cues = dict(deduction='rules masks',induction='series change',math='scale difference',
                spatial='direction relative',physical='accumulate motion',causal='influence propagate',
                analogy='relative correspondence',transfer='change direction',hypothesis='observations predict',
                creative='design constraints',diagnosis='observations error',verification='rules check',
                novel='relative constraints')
    for name,clues in cues.items():
        for i in range(24):
            xs = [tuple(rng.randint(-17,17) for _ in range(6+i%4)) for j in range(4)]
            pairs = tuple((x,oracle(name,x)) for x in xs[:3])
            yield Problem(name,tuple(clues.split()),pairs,xs[-1],3),oracle(name,xs[-1])


# ------------------------=
# FUNC: lock
# DESC: Seal input identities and evaluation sources before any held-out outcomes are examined.
# ------------------=
def lock(seed):
    rows = causal(seed)
    paths = [Path(__file__).resolve(),ROOT/'bench/fit_pathways.py',ROOT/'bench/fit_causal_paths.py',
             *(ROOT/n for n in ('adaptive.py','dam.py','dam_causal.py','dam_learning.py','dam_route.py','pathways.py')),
             *DEST.glob('*-0.1.0.json'),OUT/'recheck.json']
    return dict(protocol(rows),seed=seed,structured=seal([(vars(t),y) for t,y in structured(seed)]),
                files_sha={str(p.relative_to(ROOT)):digest(p) for p in paths},counts=list(COUNTS))


if __name__=='__main__':
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    seed = secrets.randbits(64)
    spec = lock(seed)
    (folder/'panel.json').write_bytes(canonical(spec))
    print(folder,spec['prompts'],spec['structured'],flush=True)
    first.baseline([q for _,q,_ in causal(seed)],folder)
