"""Reserve disjoint action goals. Train on the independent training split only."""
import json
import os
from pathlib import Path
import random
import secrets
import sys

import pyarrow.parquet as pq
from acf_replica import ROOT,OUT,read,digest,normalized,panel,LOCK,first
from standard import seal
from language12 import protocol
from acf.tasks import parse_task

TRAIN = ROOT.parent/'build/ariaes/piqa-train.parquet'
PIN = '6778ad6705f3c6f365e92821c14291081831d4fb5578f4856956867c1715759f'

# ------------------------=
# FUNC: group
# DESC: Collapse punctuation and case before excluding overlapping goals or duplicate alternatives.
# ------------------=
def group(row):
    return tuple(normalized(row[k]) for k in ('goal','sol1','sol2'))

# ------------------------=
# FUNC: split
# DESC: Block prior panels and reserve independent goals without inspecting any predictions.
# ------------------=
def split(seed):
    if digest(TRAIN)!=PIN:
        raise ValueError('training set drift')
    held = first.table('piqa').to_pylist()
    excluded = {w for r in held for w in group(r)}
    data = []
    for r in pq.read_table(TRAIN).to_pylist():
        key,a,b = group(r)
        if not all((key,a,b)) or a==b or {key,a,b}&excluded or r['label'] not in (0,1):
            continue
        if max(len(r[k]) for k in ('goal','sol1','sol2'))>500:
            continue
        data.append((r['goal'],r['sol1'],r['sol2'],1-2*r['label']))
        excluded.add(key)
    used = {normalized(first.parse(q)[1]) for _,q,_ in first.trials()+first.sample()+first.physical()+first.new_rows()+first.causal(True)}
    for fn,lock in ((first.panel,first.LOCK),(panel,LOCK)):
        used.update(normalized(parse_task(q)[0].intent) for g,q,_ in fn(read(lock)['seed']) if g=='piqa')
    rng = random.Random(seed)
    rng.shuffle(held)
    parts = [[],[]]
    counts = [0,0]
    for r in held:
        p,a,b = group(r)
        y = int(r['label'])
        if p in used or not p or a==b or y not in (0,1) or counts[y]>=384:
            continue
        q = ' '.join(f"{r['goal']} Which is the more likely solution? A) {r['sol1']} B) {r['sol2']} Answer A or B.".split())
        if not q.isascii() or len(q)>800 or max(len(r['sol1']),len(r['sol2']))>500:
            continue
        parse_task(q)
        parts[counts[y]%2].append(('action',q,y))
        counts[y]+=1
        used.add(p)
    if counts!=[384,384]:
        raise ValueError(('insufficient eligible goals',counts))
    return data,parts

# ------------------------=
# FUNC: reference
# DESC: Run the two control models on the exact text of both locked panels without keys.
# ------------------=
def reference():
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    seed = secrets.randbits(64)
    data,parts = split(seed)
    rows = sum(parts,[])
    lock = dict(protocol(rows),seed=seed,code=digest(Path(__file__)),train=seal(data),samples=len(data),
                build=folder.name,panels=list(map(seal,parts)),source=PIN)
    (folder/'actions.json').write_text(json.dumps(lock,indent=2)+'\n')
    print(folder,len(data),lock['panels'],flush=True)
    first.baseline([q for _,q,_ in rows],folder)

if __name__=='__main__' and sys.argv[1:]==['reference']:
    reference()
