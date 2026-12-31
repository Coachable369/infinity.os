"""Harder contrasts, natural causal reasoning and counterfactual dependency transfer."""
import json
import os
import random
import secrets
import sys
from zipfile import ZipFile
from simverb import ARCHIVE, SOURCE, SOURCE_SHA, SHA, TEMPLATES, PARENT, MODEL_SHA, baseline
from standard import ROOT, SUFFIX, read, seal, digest
from induction import REVERSE
from human_hermes import fingerprint

COPA = SOURCE.with_name('copa.parquet')
COPA_SHA = '247a7f586c5cc706eb18a15ad20f1a5b543b9c7af0df4161df138a25edc95d67'
TRAIN_SHA = '8e243c3a2428837f5725f19885ddf3a83eecb6874474606a2ca1d1e6dd5bd6d7'

# ------------------------=
# FUNC: causal
# DESC: Read only one pinned SuperGLUE COPA partition, keeping the correct option separate.
# ------------------=
def causal(train=False):
    import pyarrow.parquet as pq
    source = COPA.with_name('copa-train.parquet') if train else COPA
    if digest(source)!=(TRAIN_SHA if train else COPA_SHA):
        raise ValueError('changed COPA partition')
    rows = []
    for r in pq.read_table(source).to_pylist():
        q = f"{r['premise']} Which is the more likely {r['question']}? A) {r['choice1']} B) {r['choice2']} Answer A or B."
        rows.append(('causal',q,1-r['label']))
    return rows

# ------------------------=
# FUNC: dependencies
# DESC: Generate DAGs and evaluate by forward construction before permuting the displayed rules.
# ------------------=
def dependencies(rng,domain):
    rows = []
    for i in range(64):
        yes = i%2
        swap = i//2%2
        while True:
            names = rng.sample('ABCDEFGHIJKLMNOPQRSTUVWXYZ',15)
            facts = set(rng.sample(names[:6],4))
            rules = []
            depth = [0]*6
            for j in range(6,15):
                a,b = rng.sample(range(j),2)
                rules.append((names[j],names[a],rng.choice(['and','or']),names[b]))
                depth.append(1+max(depth[a],depth[b]))
            if depth[-1]<4:
                continue
            blocked = rng.choice(names[:13])
            results = []
            for removed in ('',blocked):
                active = facts-{removed}
                for t,a,op,b in rules:
                    if t!=removed and (all if op=='and' else any)(u in active for u in (a,b)):
                        active.add(t)
                results.append(names[-1] in active)
            if results[-1]==yes and (yes or results[0]):
                break
        rng.shuffle(rules)
        start = ', '.join(sorted(facts))
        clauses = '; '.join(f'{t} needs {a} {op} {b}' for t,a,op,b in rules)
        q = f'{domain}. Available: {start}. Rules: {clauses}. With {blocked} disabled, is {names[-1]} available?'
        rows.append((domain,q+(REVERSE if swap else SUFFIX),int(yes!=swap)))
    return rows

# ------------------------=
# FUNC: harder
# DESC: Use the excluded middle bands of SimVerb, with zero SimLex or dev pairs.
# ------------------=
def harder(rng):
    if digest(ARCHIVE)!=SOURCE_SHA or digest(SOURCE)!=SHA:
        raise ValueError('changed contrasts')
    seen = {tuple(sorted(line.split()[:2])) for line in SOURCE.read_text().splitlines()}
    pools = [[],[]]
    with ZipFile(ARCHIVE) as z:
        for split in ['500-dev','3000-test']:
            for line in z.read('data/SimVerb-'+split+'.txt').decode().splitlines():
                a,b,_,score,*_ = line.split()
                pair = tuple(sorted((a,b)))
                s = float(score)
                if split=='3000-test' and pair not in seen and (3<s<=4 or 6<=s<7):
                    pools[int(s>=6)].append((a,b))
                seen.add(pair)
    for y,pool in enumerate(pools):
        for i,(a,b) in enumerate(rng.sample(pool,96)):
            swap = i%2
            q = TEMPLATES[i//2%4].format(a,b)+(REVERSE if swap else SUFFIX)
            yield ('near',q,y^swap)

# ------------------------=
# FUNC: sheet
# DESC: Replay each independent domain under a common entropy-drawn seed.
# ------------------=
def sheet(seed):
    rng = random.Random(seed)
    rows = causal()+list(harder(rng))
    for name in ('Supply chain','Signal network'):
        rows += dependencies(rng,name)
    rng.shuffle(rows)
    if len(rows)!=420 or len({q for _,q,_ in rows})!=420:
        raise ValueError('invalid battery')
    return rows

# ------------------------=
# FUNC: protocol
# DESC: Bind every row and the CPU model identities before any scoring.
# ------------------=
def protocol(rows,seed):
    return dict(seed=seed,keys=seal(rows),prompts=fingerprint([q for _,q,_ in rows]),
                model=PARENT['model'],bank=PARENT['bank'],hermes=MODEL_SHA,copa=COPA_SHA,
                simverb=SOURCE_SHA,policy='No compensation across domains. Ties and omissions fail.')

if __name__=='__main__':
    seed = int(sys.argv[1]) if len(sys.argv)>1 else secrets.randbits(64)
    rows = sheet(seed)
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,seed,flush=True)
    (folder/'lock.json').write_text(json.dumps(protocol(rows,seed),indent=2)+'\n')
    baseline([q for _,q,_ in rows],folder)
