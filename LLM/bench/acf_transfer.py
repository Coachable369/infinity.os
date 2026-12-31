"""Two observations in separate source domains, a novel target assignment, and a constrained design task."""
from itertools import combinations
from pathlib import Path
import tempfile
import json
import secrets
import random
import os
from standard import ROOT,digest,seal
from acf.engine import Goal,Fabric
from acf.native import Native
from acf.experience import Profile,Event,TRUST,RIGHTS,attest,fact_map
from acf.tasks import relations
from fabric_tools import construct,transfer

# ------------------------=
# FUNC: trials
# DESC: Draw disjoint opaque identifiers for training, transfer and independent exhaustive design checks.
# ------------------=
def trials(seed):
    rng = random.Random(seed)
    ids = iter(rng.sample(range(100000,999999),24*20))
    for i in range(24):
        names = ['p'+str(next(ids)) for _ in range(20)]
        a,b,c,d,e,f = names[8:14]
        resources = names[14:]
        rng.shuffle(resources)
        mapping = dict(zip(resources,((a,b),(c,d),(a,c),(b,d),(e,a),(f,b)),strict=True))
        yield names[:8],mapping,(a,b,c,d),[(resources[0],resources[1])]

# ------------------------=
# FUNC: run
# DESC: Use signed evidence without target labels or target persistence. Compare against a direct join and enumeration.
# ------------------=
def run():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    seed = secrets.randbits(64)
    tasks = list(trials(seed))
    report = dict(seed=seed,build=out.name,task_digest=seal(tasks),tests=len(tasks),promoted=False,
                  code=digest(Path(__file__)),tools=digest(ROOT/'fabric_tools.py'))
    (out/'lock.json').write_text(json.dumps(report))
    native = Native()
    try:
        fabric = Fabric(native)
        keys = {k:secrets.token_bytes(32) for k in TRUST}
        with tempfile.TemporaryDirectory(dir=out) as root:
            profile = Profile(root,'lab',secrets.token_bytes(32),keys,RIGHTS,lambda old,new:
                              not fact_map(new) and len(new['edges'])==len(old['edges'])+1)
            counts = dict(zero=0,one=0,two=0,join=0,false_recall=0,plans=0,enumeration=0,unsupported=0)
            for i,(names,resources,needs,conflicts) in enumerate(tasks):
                a,b,c,d,x,y,z,foil = names
                goal = Goal(x,(z,foil)[::1-2*(i%2)],'choice','third')
                mapping = {a:c,b:d}
                context = relations([(x,c),(d,z),(y,foil)],'third')
                sources = ('first','second')
                for j,arm in enumerate(('zero','one','two')):
                    if j:
                        event = Event('semantic',a,b,sources[j-1],'verified',arm+str(i))
                        profile.learn(event,attest(keys['verified'],'lab',event),profile.snapshot()[0])
                    graph = transfer(profile,'third',sources,mapping)
                    r = fabric.decide(goal,context=context,profile=graph)
                    counts[arm] += int(r.index==i%2)
                counts['join'] += int(any(mapping.get(row['target'])==d and mapping.get(row['subject'])==c
                                           for row in profile.snapshot()[1]['records']))
                counts['false_recall'] += int(fabric.decide(Goal(x,goal.options,'recall','third'),
                                                              context=context,profile=graph).index is not None)
                valid = {frozenset(pair) for pair in combinations(resources,2) if
                         set(needs)<=set(resources[pair[0]])|set(resources[pair[1]]) and
                         set(pair)!=set(conflicts[0])}
                design = construct(fabric,needs,resources,conflicts,2)
                found = set(map(frozenset,design.verified))
                counts['plans'] += int(bool(found) and found<=valid)
                counts['unsupported'] += len(found-valid)
                counts['enumeration'] += int(bool(valid))
            report.update(counts=counts,records=len(profile.snapshot()[1]['records']),
                          target_records=sum(r['domain']=='third' for r in profile.snapshot()[1]['records']))
            report['passed'] = (counts['two']>max(counts['zero'],counts['one']) and
                                counts['plans']==counts['enumeration']==counts['two']==counts['join']==len(tasks)
                                and not (counts['unsupported'] or counts['false_recall'] or report['target_records']))
            (out/'transfer.json').write_text(json.dumps(report,indent=2)+'\n')
            print(report,flush=True)
            if not report['passed']:
                raise SystemExit(2)
    finally:
        native.close()

if __name__=='__main__':
    run()
