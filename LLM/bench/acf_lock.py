"""Freeze an additional matched CPU panel before observing any predictions."""
import json
import os
import random
import secrets
import sys
from standard import ROOT,BIN,digest,seal,read
from frozen12 import new_rows
from replicate12 import sample
from cross_domain import physical
from language12 import trials,normalized,table,protocol
from transfer12 import causal
from contextual import parse
from simverb import baseline
from acf.tasks import parse_task
from acf.native import WORKER

OUT = ROOT/'bench/results/acf'
LOCK = OUT/'lock.json'

from release_compat import current_panel

# ------------------------=
# FUNC: panel
# DESC: Generate new symbol networks and select unseen normalized validation premises across two datasets.
# ------------------=
def panel(seed):
    rng = random.Random(seed)
    used = {normalized(parse(q)[1]) for _,q,_ in trials()+sample()+physical()+new_rows()+causal(True)}
    rows = []
    for source in ('ecare-validation','piqa'):
        items = table(source).to_pylist()
        rng.shuffle(items)
        counts = [0,0]
        for row in items:
            p = row.get('premise',row.get('goal'))
            y = int(row['label'])
            if counts[y]>=48 or normalized(p) in used:
                continue
            a,b = (row['sol1'],row['sol2']) if source=='piqa' else (row['choice1'],row['choice2'])
            q = ' '.join(f"{p} Which is the more likely {row.get('question','solution')}? A) {a} B) {b} Answer A or B.".split())
            if not q.isascii() or len(q)>800 or max(len(a),len(b))>500:
                continue
            counts[y] += 1
            rows.append((source,q,y))
            used.add(normalized(p))
        if counts!=[48,48]:
            raise ValueError('insufficient questions')
    for group,depth in [('composition',3),('horizon',7),('detour',5)]:
        for i in range(24):
            vs = ['n'+str(x) for x in rng.sample(range(1000,9999),depth+6)]
            links = list(zip(vs[:depth],vs[1:depth+1]))+[(vs[2],vs[0]),(vs[-4],vs[-3]),(vs[-3],vs[-1])]
            avoid = ''
            if group=='detour':
                links.append((vs[0],vs[-4]))
                avoid = vs[-4]
            rng.shuffle(links)
            data = ', '.join(a+'>'+b for a,b in links)
            a,b = (vs[depth],vs[-1])[::1-2*(i%2)]
            rows.append((group,f'Links: {data}. Avoid: {avoid}. From {vs[0]} which is reachable? A) {a} B) {b} Answer A or B.',i%2))
    # Cross-domain pairs are evaluation stimuli only. No concept identifiers enter the runtime from this table.
    groups = [('telescope star microscope cell','oven bread kiln pottery','author novel architect building',
               'key lock password account','wheel road propeller water','root tree foundation house',
               'thermometer temperature compass direction','seed plant egg bird','map land blueprint building',
               'pupil eye aperture camera','fuel engine food body','conductor orchestra coach team',
               'library book museum painting','battery electricity reservoir water','branch tree tributary river',
               'skeleton body frame bicycle','needle sew brush paint','scissors cut glue join',
               'ear sound tongue taste','tadpole frog caterpillar butterfly','letter word brick wall',
               'rudder ship steering car','chef kitchen pilot cockpit','dial clock gauge pressure'),
              ('sieve flour net leaves','cushion impact blanket cold','funnel liquid chute grain',
               'lever rock pulley cargo','clip paper peg clothing','wick oil sponge water',
               'umbrella rain canopy sun','lid pot cork bottle','magnet iron tape dust',
               'broom floor rake garden','flippers swimming wings flying','rope bundle belt waist',
               'mirror light wall sound','sail wind turbine current','ladder height ramp elevation',
               'valve pipe gate fence','ruler length scale weight','flashlight darkness whistle silence',
               'anchor boat brake wheel','glove hand sleeve cable','filter coffee mesh gravel',
               'stitch fabric staple pages','coat warmth cooler ice','helmet head shell turtle')]
    for name,items in zip(('analogy','functional_transfer'),groups):
        for i,line in enumerate(items):
            x,y,z,answer = line.split()
            foil = rng.choice([s.split()[-1] for s in items if s.split()[-1]!=answer])
            a,b = (answer,foil)[::1-2*(i%2)]
            rows.append((name,f'{x} is to {y} as {z} is to which? A) {a} B) {b} Answer A or B.',i%2))
    rng.shuffle(rows)
    for _,q,_ in rows:
        parse_task(q)
    return rows

# ------------------------=
# FUNC: identity
# DESC: Freeze parameters, inference sources, parser, reference runtime and evaluation generator.
# ------------------=
def identity(seed,rows):
    files = [*sorted((ROOT/'acf').glob('*.py')),ROOT/'bench/acf_lock.py',OUT/'bridges.json',
             ROOT/'experimental12.py',ROOT/'src/specialist.rs',ROOT/'src/bin/acf-probe.rs',WORKER,BIN/'assess']
    return dict(protocol(rows),seed=seed,files_sha={str(f.relative_to(ROOT.parent)):digest(f) for f in files})

if __name__=='__main__':
    if sys.argv[1:]==['lock']:
        seed = secrets.randbits(64)
        rows = panel(seed)
        with LOCK.open('x') as f:
            f.write(json.dumps(identity(seed,rows),indent=2)+'\n')
        print(len(rows),seed)
    elif sys.argv[1:]==['reference']:
        frozen = read(LOCK)
        rows = panel(frozen['seed'])
        if identity(frozen['seed'],rows)!=current_panel(frozen):
            raise ValueError('changed panel')
        out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        out.mkdir()
        print(out,flush=True)
        baseline([q for _,q,_ in rows],out)
    else:
        raise ValueError('lock or reference')
