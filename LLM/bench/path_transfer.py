"""Fresh directed walk problems. Independent exhaustive path enumeration for reference answers."""
import json
import os
import random
import sys
from standard import ROOT, SUFFIX, digest, read, seal
from depth import MODEL_SHA
from induction import REVERSE
from human_hermes import measure, fingerprint

SEED=763194182
FORM=dict(exact_walk=24,bounded_walk=24)
LOCK=ROOT/'bench/results/path-v1.json'

# ------------------------=
# FUNC: sheets
# DESC: Construct unseen cyclic networks and enumerate walks, balancing answers and option order.
# ------------------=
def sheets():
    rng=random.Random(SEED)
    forms=[]
    for _ in range(4):
        rows=[]
        for group,n in FORM.items():
            for i in range(n):
                yes=i%2==0
                swap=i%4>=2
                bounded=group=='bounded_walk'
                while True:
                    nodes=rng.sample('ABCDEFGHIJKLMNOPQRSTUVWXYZ',rng.randint(10,14))
                    edges=list(zip(nodes,nodes[1:]+nodes[:1]))
                    edges+=rng.sample([(u,v) for u in nodes for v in nodes if u!=v and (u,v) not in edges],5)
                    rng.shuffle(edges)
                    start=rng.choice(nodes)
                    steps=rng.randint(3,6)
                    paths=[start]
                    ends=set()
                    for _ in range(steps):
                        paths=[p+v for p in paths for u,v in edges if u==p[-1]]
                        if not bounded:
                            ends.clear()
                        ends.update(p[-1] for p in paths)
                    options=[v for v in nodes if v!=start and (v in ends)==yes and (start,v) not in edges]
                    if options:
                        break
                end=rng.choice(options)
                graph=', '.join(u+'>'+v for u,v in edges)
                k='at most' if bounded else 'exactly'
                q=rng.choice([f'Links: {graph}. Can I reach {end} from {start} in {k} {steps} steps?',
                              f'Directed edges: {graph}. Can I go from {start} to {end} in {k} {steps} steps?'])
                rows.append((group,q+(REVERSE if swap else SUFFIX),int(yes!=swap),int(yes)))
        rng.shuffle(rows)
        forms.append(rows)
    return forms
# ------------------------=
# FUNC: lock
# DESC: Bind the new forms, the minimum index gain and the existing regression policy before training.
# ------------------=
def lock(items):
    prompts=[q for rows in items for _,q,_,_ in rows]
    if len(set(prompts))!=192:
        raise ValueError('duplicate prompt')
    return dict(seed=SEED,counts=FORM,keys=[seal(s) for s in items],prompts=fingerprint(prompts),
                policy='Require +10 on the frozen volunteer index, all legacy gates, +4 correct on one new domain per form, and a gain against the parent weight control on every form.')

if __name__=='__main__':
    items=sheets()
    if sys.argv[1:]==['lock']:
        with LOCK.open('x') as f:
            f.write(json.dumps(lock(items),indent=2)+'\n')
    elif sys.argv[1:]==['hermes']:
        from hermes_matrix import MODEL
        if read(LOCK)!=lock(items) or digest(ROOT.parent/MODEL)!=MODEL_SHA:
            raise ValueError('unmatched inputs')
        d=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        d.mkdir()
        print(d,flush=True)
        measure([q for s in items for _,q,_,_ in s],d)

PROTOCOL_SHA='9a9019c74894b839d53b55ebaa7d606897323228d30c861528dde6e755e545d9'
HERMES='20261231T075219639449Z-9502'

# ------------------------=
# FUNC: locked_forms
# DESC: Reject a changed protocol, stimulus or ordering.
# ------------------=
def locked_forms():
    items=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or lock(items)!=read(LOCK):
        raise ValueError('changed transfer forms')
    return items

# ------------------------=
# FUNC: reference
# DESC: Replay the CPU Hermes observations only for the exact committed input order.
# ------------------=
def reference():
    path=LOCK.with_name('path-hermes.json')
    result=read(path)
    if (digest(path)!='42b1beebe989fa76e9c4f0a46b590c567a67f1461c85677ff03f86132c764d6f'
        or result['sha256']!=read(LOCK)['prompts'] or result['build']!=HERMES or len(result['logits'])!=192):
        raise ValueError('unpaired Hermes trial')
    return [a-b for a,b in result['logits']]
