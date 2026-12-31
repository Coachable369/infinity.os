"""Learn utility from specialist outcomes on small graphs and test composition on larger unseen ones."""
import json
import os
import random
import numpy as np
from standard import ROOT,read,digest
from circuit import ROUTES,worker,features,choose,transfer

# ------------------------=
# FUNC: sample
# DESC: Independently simulate directed frontiers and compare pairwise signs on generated series.
# ------------------=
def sample(seed,held):
    rng=random.Random(seed)
    for i in range(48 if held else 160):
        n=rng.randint(9,12) if held else rng.randint(4,7)
        vertices=rng.sample('ABCDEFGHIJKLMNOPQRSTUVWXYZ',n)
        # Mix cycles with merging paths. Without merges a spanning ring forces monotone counts.
        if i%3==0:
            pairs=[(v,rng.choice(vertices)) for v in vertices]
            pairs.extend((vertices[0],v) for v in vertices[1:n//2+1])
            pairs=list(dict.fromkeys(pairs))
        else:
            pairs=list(zip(vertices,vertices[1:]+vertices[:1]))
            pairs+=rng.sample([(a,b) for a in vertices for b in vertices if a!=b and (a,b) not in pairs],n//2)
        edges=[a+'>'+b for a,b in pairs]
        start=vertices[0]
        seen=active={start}
        shapes=[[],[]]
        for _ in range(7 if held else 4):
            active={b for a,b in pairs if a in active}
            seen=seen|active
            for shape,nodes in zip(shapes,[active,seen]):
                shape.append(len(nodes))
        ref=shapes[i%2].copy()
        if i%4>=2:
            ref=[x+4 for x in ref]
            j=rng.randrange(len(ref))
            ref[j]+=rng.choice([-2,-1,1,2])
        # Preserve direction but perturb long-range order on non-monotone examples.
        if i%3==0:
            ref=[1]
            for left,right in zip(shapes[0],shapes[0][1:]):
                ref.append(ref[-1]+int(np.sign(right-left))*rng.randint(1,3))
            ref=[v-min(ref) for v in ref]
        answers=[]
        for shape in shapes:
            for adjacent in (False,True):
                answers.append(all(np.sign(int(shape[j]-shape[k]))==np.sign(int(ref[j]-ref[k]))
                                   for j in range(1,len(ref)) for k in (range(j-1,j) if adjacent else range(j))))
        yield dict(edges=edges,start=start,reference=ref),answers

# ------------------------=
# FUNC: instruction
# DESC: Use new sentence templates and longer graphs at evaluation, keeping the task vocabulary shared.
# ------------------=
def instruction(index,held):
    count,pattern=ROUTES[index]
    return (f'Check the {pattern} of the counts reachable in {count} each step against this reference.' if held
            else f'For {count} the given hop counts compare the {pattern} of the frontier sizes.')

# ------------------------=
# FUNC: experiment
# DESC: Fit a regularized utility predictor for all chains and compare every constant policy on the same holdout.
# ------------------=
def experiment():
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    entry=read(ROOT/'artifacts/versions.json')['versions']['0.11.0']
    terms=sorted(set.union(*(features(instruction(i,False)) for i in range(4))))
    x=[];y=[]
    with worker(entry) as proc:
        try:
            for task,targets in sample(81183,False):
                outputs=transfer(proc,**task,routes=range(4))
                for i,truth in enumerate(targets):
                    observed=features(instruction(i,False))
                    x.append([int(t in observed) for t in terms])
                    y.append([int(o['decision']==truth) for o in outputs])
            x=np.array(x,dtype=float)
            # Balance informative disagreements so common cases do not drown out order-sensitive decisions.
            importance=np.array([8. if row[0]!=row[1] else 1. for row in y])
            xt=x.T*importance
            coef=np.linalg.solve(xt@x+np.eye(len(terms)),xt@np.array(y))
            policy=dict(bank=entry['bank'],version='0.11.0',routes=ROUTES,weights=dict(zip(terms,coef.tolist())))
            file=out/'policy.json'
            file.write_text(json.dumps(policy,indent=2,allow_nan=False)+'\n')
            records=[]
            for task,targets in sample(9531681,True):
                outputs=transfer(proc,**task,routes=range(4))
                choices=[choose(policy,instruction(i,True)) for i in range(4)]
                records.append(dict(task=task,targets=targets,choices=choices,outputs=outputs))
        finally:
            proc.stdin.close()
    scores=[sum(r["outputs"][j]["decision"]==answer for r in records for answer in r["targets"]) for j in range(4)]
    adaptive=sum(r['outputs'][j]['decision']==a for r in records for j,a in zip(r['choices'],r['targets'],strict=True))
    result=dict(build=out.name,policy=digest(file),train=len(y),test=len(records)*4,fixed=scores,adaptive=adaptive)
    print(result)
    (out/'routing.json').write_text(json.dumps(dict(result,records=records),separators=(',',':'))+'\n')
    if adaptive<=max(scores):
        raise ValueError('no transfer beyond the strongest constant policy')

if __name__=='__main__':
    experiment()
