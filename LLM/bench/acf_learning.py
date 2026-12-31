"""Prospective transfer, interference and efficiency tests with disposable local identities."""
import json
import os
import random
import secrets
import statistics
import tempfile
from dataclasses import replace

from standard import ROOT,seal,read
from acf.engine import Fabric,Goal
from acf.tasks import relations
from acf.native import Native
from acf.experience import Profile,Event,attest,TRUST,RIGHTS,fact_map
from acf.graph import Graph

# ------------------------=
# FUNC: generate
# DESC: Independently generate a branching curriculum and reserve the final question of each chain.
# ------------------=
def generate(seed):
    rng = random.Random(seed)
    ids = iter(rng.sample(range(100000,999999),24*10))
    return [['v'+str(next(ids)) for _ in range(10)] for _ in range(24)]

# ------------------------=
# FUNC: run
# DESC: Measure before and after in disjoint profiles, verifying every retained binding on each update.
# ------------------=
def run():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    seed = secrets.randbits(64)
    items = generate(seed)
    result = dict(seed=seed,items=seal(items),build=folder.name,promoted=False)
    (folder/'lock.json').write_text(json.dumps(result))
    native = Native()
    try:
        f = Fabric(native)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=folder) as root:
            # ------------------------=
            # FUNC: guard
            # DESC: Exercise previously established facts through the actual reader before each commit.
            # ------------------=
            def guard(old,new):
                graph = Graph.restore(new['edges'])
                for (domain,u),v in fact_map(old).items():
                    task = Goal(u,(v,'decoy'),'recall',domain)
                    if f.decide(task,profile=graph).index!=0:
                        return False
                return True
            a,b = [Profile(root,user,secrets.token_bytes(32),keys,RIGHTS,guard) for user in ('alpha','beta')]
            before,after,other,blocked,interference = [],[],[],0,0
            reads = []
            for i,terms in enumerate(items):
                src,dst,foil = terms[0],terms[6],terms[-1]
                task = Goal(src,(dst,foil) if i%2==0 else (foil,dst),'recall','course')
                graph = relations(list(zip(terms[:6],terms[1:7])),'course')
                learned = f.decide(task,context=graph)
                if learned.index!=i%2:
                    raise ValueError('invalid teaching derivation')
                before.append(learned.stats)
                event = Event('fact',src,dst,'course','verified','test'+str(i))
                # Independent oracle uses the generator's source chain, never the model prediction.
                serial = a.snapshot()[0]
                a.learn(event,attest(keys['verified'],'alpha',event),serial)
                wrong = replace(event,target=foil,reference='forged'+str(i))
                for proof in (attest(keys['verified'],'alpha',event),attest(keys['verified'],'alpha',wrong)):
                    try:
                        a.learn(wrong,proof,serial+1)
                    except (PermissionError,ValueError):
                        blocked += 1
                r = f.decide(task,profile=a.graph('course'))
                after.append(r.stats)
                reads.append(r.index==i%2)
                other.append(f.decide(task,profile=b.graph('course')).index)
            for i,t in enumerate(items):
                distract = Event('semantic',t[0],t[8],'unrelated','external','noise'+str(i))
                a.learn(distract,attest(keys['external'],'alpha',distract),a.snapshot()[0])
            a.consolidate(a.snapshot()[0])
            g = a.graph('course')
            for t in items:
                interference += int(f.decide(Goal(t[0],(t[6],t[-1]),'recall','course'),profile=g).index==0)
            result.update(queries=len(items),after_correct=sum(reads),retained=interference,blocked=blocked,
                          cross_user_answers=sum(v is not None for v in other),journal_bytes=a.path.stat().st_size)
            for name,stats in [('derive',before),('reuse',after)]:
                result[name] = {k:statistics.median(s[k] for s in stats) for k in ('wall_ms','cycles','activations','cpu_ms')}
            result['passed'] = (blocked==48 and sum(reads)==interference==24 and not result['cross_user_answers']
                                and result['reuse']['cycles']<result['derive']['cycles'])
            print(result)
            (folder/'learning.json').write_text(json.dumps(result,indent=2)+'\n')
            if not result['passed']:
                raise SystemExit(1)
    finally:
        native.close()

if __name__=='__main__':
    run()
