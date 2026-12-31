"""Sealed one-expert routing trial. No protected labels reach expert selection."""
import json
from pathlib import Path
import os
import random
import secrets
import time
from collections import Counter
import numpy as np
from acf_replica import ROOT,OUT,digest,read,normalized,panel,LOCK,first
from standard import seal
from acf.native import Native,unit
from acf.bridges import Bridges
from fabric_policy import Policy,project

# ------------------------=
# FUNC: draw
# DESC: Choose unique normalized premises, excluding both earlier test panels and all validation rows from fitting.
# ------------------=
def draw(name,n,seed,excluded):
    rows = first.table(name).to_pylist()
    random.Random(seed).shuffle(rows)
    counts = [0,0]
    selected = []
    for r in rows:
        key = normalized(r['premise'])
        y = int(r['label'])
        if key in excluded or r['question']!='effect' or counts[y]>=n//2:
            continue
        if any(not r[k].isascii() or len(r[k])>500 for k in ('premise','choice1','choice2')):
            continue
        counts[y] += 1
        selected.append((r['premise'],r['choice1'],r['choice2'],1-2*y))
        excluded.add(key)
        if len(selected)==n:
            return selected
    raise ValueError('insufficient pool')

# ------------------------=
# FUNC: encode
# DESC: Encode real prompts once without answer inspection. Explicitly retain any unavailable state.
# ------------------=
def encode(native,rows):
    return [(native.encode(p),native.semantic(a)-native.semantic(b)) for p,a,b,_ in rows]

# ------------------------=
# FUNC: run
# DESC: Separate counterfactual training from blinded application. Score all arms on a new validation sample.
# ------------------=
def run():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    seed = secrets.randbits(64)
    excluded = set()
    for name in ('ecare-validation','piqa','snli-validation','rte','copa'):
        excluded.update(normalized(t.get('premise',t.get('goal'))) for t in first.table(name).to_pylist())
    train = draw('ecare-train',768,seed,excluded)
    native = Native()
    try:
        maps = Bridges()
        data = encode(native,train)
        counts = Counter(native.route(x) for x,_ in data if x is not None)
        policy = Policy([i for i,_ in counts.most_common(8)])
        xs,rewards = [],[]
        for (x,diff),(_,_,_,label) in zip(data,train,strict=True):
            if x is None:
                continue
            xs.append(unit(x))
            rewards.append([np.sign(label*project(native,maps,x,diff,i)) for i in policy.experts])
        policy.fit(np.stack(xs),np.array(rewards))
        fixed = policy.experts[int(np.argmax(policy.reward))]
        state = dict(experts=policy.experts,bias=policy.reward.tolist(),matrix=policy.state.tolist())
        (out/'policy.json').write_text(json.dumps(state,allow_nan=False))
        used = {normalized(first.parse(q)[1]) for _,q,_ in first.trials()+first.new_rows()+first.causal(True)}
        for gen,lock in ((first.panel,first.LOCK),(panel,LOCK)):
            used.update(normalized(first.parse(q)[1]) for g,q,_ in gen(read(lock)['seed']) if g=='ecare-validation')
        rows = draw('ecare-validation',192,seed,used)
        report = dict(build=out.name,seed=seed,train=seal(train),test=seal(rows),n=len(rows),
                      fitted=policy.samples,weights=seal(state),code=digest(Path(__file__)),promoted=False,
                      router=digest(ROOT/'fabric_policy.py'),runtime=digest(OUT/'recheck.json'),experts=policy.experts)
        (out/'lock.json').write_text(json.dumps(report,indent=2))
        qs = encode(native,rows)
        rng = random.Random(seed+1)
        report['arms'] = {}
        for name in ('identity','ordinary','fixed','random','learned'):
            values,chosen = [],[]
            t = time.process_time()
            for x,diff in qs:
                if x is None:
                    values.append(0.)
                    continue
                if name=='identity':
                    expert = None
                elif name=='ordinary':
                    expert = native.route(x)
                elif name=='fixed':
                    expert = fixed
                elif name=='random':
                    expert = rng.choice(policy.experts)
                else:
                    expert = policy.select(x)
                chosen.append(expert)
                values.append(project(native,maps,x,diff,expert))
            cpu = time.process_time()-t
            outcomes = [int(v*r[3]>0) for v,r in zip(values,rows,strict=True)]
            report['arms'][name] = dict(correct=sum(outcomes),answers=sum(v!=0 for v in values),
                                       calls=sum(i is not None for i in chosen),routes=len(set(chosen)-{None}),
                                       outcomes=outcomes,parent_cpu_s=cpu)
            print(name,sum(outcomes),len(chosen),len(set(chosen)),flush=True)
        report['improved'] = report['arms']['learned']['correct']>max(arm['correct'] for k,arm in report['arms'].items() if k!='learned')
        (out/'route.json').write_text(json.dumps(report,indent=2)+'\n')
    finally:
        native.close()

if __name__=='__main__':
    run()
