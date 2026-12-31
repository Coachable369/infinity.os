"""Freeze a second sample of distinct physical goals after fitting the story model."""
import json
import os
import random
from standard import ROOT, digest
from language12 import table, trials, normalized, protocol
from simverb import baseline
from cross_domain import physical

STORY = '20261231T090859898412Z-15326'
FIT = '20261231T090717757559Z-15199'
SEED = 90272143

# ------------------------=
# FUNC: sample
# DESC: Hold out every earlier physical goal, including rephrasings that differ only in punctuation.
# ------------------=
def sample():
    blocked = {normalized(q.split(' Which is the more likely')[0]) for g,q,_ in physical()+trials()
               if g in ('piqa','physical')}
    pool = table('piqa').to_pylist()
    random.Random(SEED).shuffle(pool)
    rows = []
    for t in pool:
        key = normalized(t['goal'])
        if key in blocked:
            continue
        q = f"{t['goal']} Which is the more likely solution? A) {t['sol1']} B) {t['sol2']} Answer A or B."
        q = ' '.join(q.split())
        if q.isascii() and len(q.encode())<=950:
            blocked.add(key)
            rows.append(('replication',q,1-int(t['label'])))
        if len(rows)==192:
            return rows
    raise ValueError('insufficient novel goals')

# ------------------------=
# FUNC: lock
# DESC: Bind refit parameters and experimental code to the new prompts and keys.
# ------------------=
def lock(rows):
    return dict(protocol(rows),seed=SEED,story=digest(ROOT/'runs'/STORY/'story.json'),
                fit=digest(ROOT/'runs'/FIT/'fit.json'))

if __name__=='__main__':
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    rows = sample()
    (out/'lock.json').write_text(json.dumps(lock(rows),indent=2)+'\n')
    baseline([q for _,q,_ in rows],out)
