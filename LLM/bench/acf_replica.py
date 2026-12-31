"""Prospective independent draw and frozen evidence-first routing. Keep the first study intact."""
import os
import random
import json
import secrets
import sys
from pathlib import Path
import acf_lock as first
from acf_lock import ROOT,OUT,read,digest,normalized,parse,parse_task,baseline
from acf.reader import resolve

LOCK = OUT/'replication.json'

# ------------------------=
# FUNC: panel
# DESC: Exclude every prior premise, reserve fresh directed networks, and test held-out relation families.
# ------------------=
def panel(seed):
    used = {normalized(parse(q)[1]) for _,q,_ in first.trials()+first.sample()+first.physical()+first.new_rows()+first.causal(True)}
    prior = first.panel(read(first.LOCK)['seed'])
    used.update(normalized(parse(q)[1]) for g,q,_ in prior if g in ('piqa','ecare-validation'))
    rng = random.Random(seed)
    rows = []
    for name in ('piqa','ecare-validation'):
        pool = first.table(name).to_pylist()
        rng.shuffle(pool)
        count = [0,0]
        for t in pool:
            x = t.get('goal',t.get('premise'))
            y = int(t['label'])
            if count[y]>=48 or normalized(x) in used:
                continue
            a,b = (t['sol1'],t['sol2']) if name=='piqa' else (t['choice1'],t['choice2'])
            q = ' '.join(f"{x} Which is the more likely {t.get('question','solution')}? A) {a} B) {b} Answer A or B.".split())
            if len(q)>800 or not q.isascii() or max(len(a),len(b))>500:
                continue
            rows.append((name,q,y))
            count[y] += 1
            used.add(normalized(x))
        if count!=[48,48]:
            raise ValueError('insufficient unseen premises')
    for group,depth in [('composition',4),('horizon',7),('detour',6)]:
        for i in range(24):
            ids = ['z'+str(n) for n in rng.sample(range(10000,99999),depth+7)]
            links = list(zip(ids[:depth],ids[1:depth+1]))
            links.extend([(ids[3],ids[1]),(ids[1],ids[-5]),(ids[-5],ids[0]),(ids[-4],ids[-3]),(ids[-3],ids[-1])])
            avoid = ''
            if group=='detour':
                avoid = ids[-3]
                links.append((ids[1],ids[-4]))
            rng.shuffle(links)
            data = ', '.join(a+'>'+b for a,b in links)
            a,b = (ids[depth],ids[-1])[::1-2*(i%2)]
            rows.append((group,f'Links: {data}. Avoid: {avoid}. From {ids[0]} which is reachable? A) {a} B) {b} Answer A or B.',i%2))
    pairs = {
        'analogy': ('puppy dog kitten cat','calf cow foal horse','kitten cat cub bear','duckling duck chick chicken',
                    'cub lion lamb sheep','sapling tree infant adult','egg chicken acorn oak','larva insect child adult',
                    'poet poem sculptor statue','carpenter table baker loaf','painter portrait composer symphony','bee honey cow milk',
                    'writer book director movie','spider web bird nest','tailor suit mason wall','hen egg sheep wool',
                    'tree forest fish school','wolf pack bee swarm','sheep flock soldier army','singer choir player team',
                    'card deck page book','petal flower finger hand','room building chapter novel','minute hour month year'),
        'functional_transfer': ('pen ink car gasoline','torch battery furnace coal','stomach digestion lung respiration',
                   'fan cooling stove heating','pump water heart blood','razor hair mower grass','drill hole printer document',
                   'submarine ocean aircraft sky','knife slice hammer strike','compass navigation dictionary definition',
                   'camera photograph microphone recording','soap washing toothpaste brushing','shovel digging saw cutting',
                   'fridge cold oven heat','shoes feet hat head','curtain privacy insulation warmth','shield sword firewall attack',
                   'bell sound lantern light','clock time odometer distance','book reading piano music','brake stop accelerator speed',
                   'binoculars distance microscope detail','dam river switch circuit','roots nutrients antenna signals')}
    for family,items in pairs.items():
        for i,item in enumerate(items):
            x,y,z,v = item.split()
            foil = rng.choice([r.split()[-1] for r in items if r.split()[-1]!=v])
            a,b = (v,foil)[::1-2*(i%2)]
            rows.append((family,f'{x} is to {y} as {z} is to which? A) {a} B) {b} Answer A or B.',i%2))
    rng.shuffle(rows)
    qs = {q for _,q,_ in rows}
    if len(qs)!=len(rows) or qs.intersection(q for _,q,_ in prior):
        raise ValueError('overlap')
    for q in qs:
        parse_task(q)
    return rows

# ------------------------=
# FUNC: identity
# DESC: Pin local inputs, evaluation rules, trained mappings and both readers before prediction.
# ------------------=
def identity(seed,rows):
    lock = first.identity(seed,rows)
    files = [Path(__file__),ROOT/'bench/acf_eval.py',ROOT/'bench/results/acf/lock.json',
             ROOT/'data/world.tsv',ROOT/'data/dialogue.tsv',ROOT/'verbal.py',ROOT/'versions.py',
             *(OUT/'weights').glob('*.bin'),*(OUT.parent/'context12'/f'{s}.json' for s in ('fit','story','activation'))]
    lock['files_sha'].update({str(p.relative_to(ROOT.parent)):digest(p) for p in files})
    return lock

if __name__=='__main__':
    if sys.argv[1:]==['reference']:
        seed = secrets.randbits(64)
        rows = panel(seed)
        lock = identity(seed,rows)
        with LOCK.open('x') as f:
            f.write(json.dumps(lock,indent=2)+'\n')
        ref = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        ref.mkdir()
        print(ref,flush=True)
        baseline([q for _,q,_ in rows],ref)
    elif len(sys.argv)==2:
        from acf_eval import run
        run(ROOT/'runs'/sys.argv[1],LOCK,panel,identity,resolve)
    else:
        raise ValueError('reference or reference ID')
