"""Recover structural correspondences from independently relabeled domains before answering unseen queries."""
from pathlib import Path
import json
import tempfile
import secrets
import random
import os
import time

from standard import ROOT,seal,digest
from acf.native import Native
from acf.engine import Fabric,Goal
from acf.experience import Profile,Event,attest,RIGHTS,TRUST
from acf.tasks import relations
from fabric_tools import transfer
from fabric_alignment import align

# ------------------------=
# FUNC: generate
# DESC: Hold out new endpoint assignments and branch patterns. Neither mapped endpoint appears in teaching events.
# ------------------=
def generate(seed):
    rng = random.Random(seed)
    names = iter(rng.sample(range(100000,999999),48*32))
    for i in range(48):
        n = rng.randrange(7,14)
        a,b = [['r'+str(next(names)) for _ in range(n)] for _ in range(2)]
        start,end,other = ['r'+str(next(names)) for _ in range(3)]
        edges = [(x,x+1) for x in range(n-1)]
        extra = [(x,y) for x in range(n) for y in range(x+2,n)]
        edges += rng.sample(extra,rng.randrange(1,n))
        u,v = rng.sample(range(n),2)
        if (u,v) in edges:
            u,v = v,u
        left,right = [[(arr[x],arr[y]) for x,y in edges] for arr in (a,b)]
        rng.shuffle(left)
        rng.shuffle(right)
        perm = rng.sample(b,n)
        yield left,right,a[u],a[v],b[u],b[v],start,end,other,dict(zip(a,perm))

# ------------------------=
# FUNC: run
# DESC: Compare identical inference with no transfer, random transfer, degree matching and structural refinement.
# ------------------=
def run():
    seed = secrets.randbits(64)
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    tasks = list(generate(seed))
    report = dict(seed=seed,build=out.name,tests=len(tasks),keys=seal(tasks),promoted=False,
                  files={p.name:digest(p) for p in [Path(__file__),ROOT/'fabric_alignment.py',ROOT/'fabric_tools.py',
                                                    ROOT/'bench/results/acf/recheck.json']})
    (out/'lock.json').write_text(json.dumps(report))
    native = Native()
    try:
        f = Fabric(native)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=out) as root:
            p = Profile(root,'test',secrets.token_bytes(32),keys,RIGHTS,
                        lambda old,new:len(new['edges'])==len(old['edges'])+1)
            metrics = {k:dict(correct=0,wrong=0,abstain=0,comparisons=0,seconds=0.) for k in ('none','random','degree','recurrent')}
            for i,(left,right,a,b,c,d,x,y,z,shuffle) in enumerate(tasks):
                for domain in ('source','support'):
                    e = Event('semantic',a,b,domain,'verified',domain+str(i))
                    p.learn(e,attest(keys['verified'],'test',e),p.snapshot()[0])
                context = relations([(x,c),(d,y)],'unseen')
                task = Goal(x,(y,z)[::1-2*(i%2)],'choice','unseen')
                for name,m in metrics.items():
                    t = time.monotonic()
                    if name=='none':
                        mapping = {}
                    elif name=='random':
                        mapping = shuffle
                    else:
                        mapping = align(left,right,1 if name=='degree' else 8)
                    graph = transfer(p,'unseen',('source','support'),mapping)
                    res = f.decide(task,context=context,profile=graph)
                    m['seconds'] += time.monotonic()-t
                    m['comparisons'] += int(mapping.get(a)==c and mapping.get(b)==d)
                    m['abstain' if res.index is None else 'correct' if res.index==i%2 else 'wrong'] += 1
            report['arms'] = metrics
            report['passed'] = (metrics['recurrent']['correct']>max(metrics[k]['correct'] for k in ('none','random','degree'))
                                and not metrics['recurrent']['wrong'])
            (out/'alignment.json').write_text(json.dumps(report,indent=2)+'\n')
            print(report)
            if not report['passed']:
                raise SystemExit(2)
    finally:
        native.close()

if __name__=='__main__':
    run()
