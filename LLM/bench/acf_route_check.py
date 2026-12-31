"""Independent frozen contextual router replication with exact paired tests."""
import json
import os
import secrets
import random
from pathlib import Path
from math import comb
import numpy as np
from acf_routes import draw,encode,first,ROOT,OUT,seal,read,panel,LOCK,digest,normalized,Native,Bridges,Policy,project

# ------------------------=
# FUNC: paired
# DESC: Count discordant cases on paired binary outcomes and retain the two-sided exact sign probability.
# ------------------=
def paired(a,b):
    wins = sum(x>y for x,y in zip(a,b,strict=True))
    losses = sum(x<y for x,y in zip(a,b,strict=True))
    n = wins+losses
    return dict(wins=wins,losses=losses,p=min(1.,2*sum(comb(n,i) for i in range(min(wins,losses)+1))/2**n))

# ------------------------=
# FUNC: run
# DESC: Load only pinned policy values, reserve a fresh sample and pair every decision against every control.
# ------------------=
def run():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    spec = read(OUT/'route.json')
    state = read(OUT/'weights/policy.json')
    if (seal(state)!=spec['weights'] or digest(ROOT/'fabric_policy.py')!=spec['router']
            or digest(ROOT/'bench/acf_routes.py')!=spec['code'] or digest(OUT/'recheck.json')!=spec['runtime']):
        raise ValueError('policy drift')
    policy = Policy(state['experts'])
    policy.samples = spec['fitted']
    policy.state,policy.reward = np.array(state['matrix']),np.array(state['bias'])
    fixed = policy.experts[int(np.argmax(policy.reward))]
    used = {normalized(first.parse(q)[1]) for _,q,_ in first.trials()+first.new_rows()+first.causal(True)}
    for gen,lock in ((first.panel,first.LOCK),(panel,LOCK)):
        used.update(normalized(first.parse(q)[1]) for g,q,_ in gen(read(lock)['seed']) if g=='ecare-validation')
    if seal(draw('ecare-validation',spec['n'],spec['seed'],used))!=spec['test']:
        raise ValueError('original exclusion drift')
    seed = secrets.randbits(64)
    rows = draw('ecare-validation',384,seed,used)
    report = dict(build=folder.name,seed=seed,rows=seal(rows),n=len(rows),code=digest(Path(__file__)),
                  policy=digest(OUT/'route.json'),promoted=False)
    (folder/'lock.json').write_text(json.dumps(report))
    n = Native()
    try:
        maps = Bridges()
        arms = {a:[] for a in spec['arms']}
        rng = random.Random(seed+1)
        for (x,diff),(_,_,_,label) in zip(encode(n,rows),rows,strict=True):
            if x is None:
                for results in arms.values():
                    results.append(0)
                continue
            routes = dict(ordinary=n.route(x),identity=None,fixed=fixed,random=rng.choice(policy.experts),learned=policy.select(x))
            for name,i in routes.items():
                arms[name].append(int(project(n,maps,x,diff,i)*label>0))
        report.update(correct={k:sum(v) for k,v in arms.items()},outcomes=arms,
                      paired={k:paired(arms['learned'],v) for k,v in arms.items() if k!='learned'})
        print(report['correct'],report['paired'])
        (folder/'replica.json').write_text(json.dumps(report)+'\n')
    finally:
        n.close()

if __name__=='__main__':
    run()
