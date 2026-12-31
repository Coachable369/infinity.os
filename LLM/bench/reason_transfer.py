"""Fixed lexical and compositional probes. Never used to construct training tensors."""
import json
import os
import random
import sys
from standard import ROOT, SUFFIX, digest, read, seal
from depth import MODEL_SHA
from induction import REVERSE
from human_hermes import measure, fingerprint

LOCK=ROOT/'bench/results/reason-transfer-v1.json'
FORM=dict(implication=32,consistency=32,association=32,definition=24)
SEED=901874713
# Held-out semantic fields and independent vocabulary. No train split shares these templates.
FIELDS="""violin cello piano guitar flute trumpet
sandal sneaker boot slipper shoe moccasin
tulip rose orchid lily daisy sunflower
oak pine maple birch cedar willow
sword axe spear dagger bow arrow
doctor surgeon nurse dentist physician therapist
eagle hawk owl falcon crow pigeon
shark dolphin whale salmon trout tuna
silver copper iron gold aluminum zinc
peach pear mango apricot plum banana
onion carrot lettuce cabbage spinach broccoli
bus truck taxi train bicycle motorcycle
circle triangle square rectangle hexagon oval
knee wrist elbow ankle hip shoulder
wheat barley rice oats corn rye
novel poem essay story memoir biography"""

# ------------------------=
# FUNC: sheets
# DESC: Derive labels from two disconnected ordered systems and held-out language pairs.
# ------------------=
def sheets():
    from meaning_train import graph
    _,_,links,near,hold,opposites=graph()
    rng=random.Random(SEED)
    groups=[row.split() for row in FIELDS.splitlines()]
    positives=sorted({tuple(sorted((a,b))) for a,b in hold if a!=b and a.isascii() and b.isascii()})
    rng.shuffle(positives)
    seen=set()
    forms=[]
    for j in range(4):
        rows=[]
        for group,n in FORM.items():
            for i in range(n):
                yes=i%2==0
                swap=i%4>=2
                if group in ('consistency','implication'):
                    size=rng.randint(5,8)
                    path=rng.sample(list('ABCDEFGHIJKLMNOPQRSTUVXYZ'),size+3)
                    start,end=path[0],path[size-1]
                    links0=list(zip(path[:size-1],path[1:size]))+list(zip(path[size:-1],path[size+1:]))
                    if group=='implication':
                        if not yes:
                            if rng.randrange(2):
                                start,end=end,start
                            else:
                                end=path[-1]
                        facts=[f'Every {a} is a {b}' for a,b in links0]
                        query=f'Must every {start} be a {end}?'
                    else:
                        flags=[rng.choice([0,1]) for _ in links0]
                        diff=(sum(flags[:size-1])%2==1)==yes
                        facts=[]
                        for (a,b),flag in zip(links0,flags):
                            if rng.randrange(2):
                                a,b=b,a
                            facts.append(f'{a} {"differs from" if flag else "agrees with"} {b}')
                        query=f'Does {start} {"differ from" if diff else "agree with"} {end}?'
                    rng.shuffle(facts)
                    q='. '.join(facts+[query])
                else:
                    while True:
                        if group=='association':
                            x,y=rng.sample(groups,2)
                            a,b=rng.sample(x,2)
                            if not yes:
                                b=rng.choice(y)
                        else:
                            a,b=positives.pop()
                            if not yes:
                                b=positives.pop()[1]
                                if b in links.get(a,()) or b in near.get(a,()):
                                    continue
                        key=tuple(sorted((a,b)))
                        if key not in seen and a!=b:
                            seen.add(key)
                            break
                    q=(rng.choice(['Are {} and {} related concepts?', 'Would you associate {} with {}?'])
                       if group=='association' else rng.choice(['In one sense, can {} mean {}?', 'Is {} a synonym for {}?'])).format(a,b)
                rows.append((group,q+(REVERSE if swap else SUFFIX),int(yes!=swap),int(yes)))
        rng.shuffle(rows)
        forms.append(rows)
    return forms

# ------------------------=
# FUNC: lock
# DESC: Bind task order, rubric, response orientation and complete prompts before training.
# ------------------=
def lock(forms):
    prompts=[q for rows in forms for _,q,_,_ in rows]
    if len(set(prompts))!=480:
        raise ValueError('missing items')
    return dict(seed=SEED,counts=FORM,keys=[seal(rows) for rows in forms],prompts=fingerprint(prompts),
                policy='Keep every 0.6 gate. No loss in any new count or coverage. Require >=4 new native correct in one domain on every form and improvement over a parent-weight control.')

if __name__=='__main__':
    items=sheets()
    if sys.argv[1:]==['lock']:
        with LOCK.open('x') as f:
            f.write(json.dumps(lock(items),indent=2)+'\n')
    elif sys.argv[1:]==['hermes']:
        from hermes_matrix import MODEL
        if digest(ROOT.parent/MODEL)!=MODEL_SHA or read(LOCK)!=lock(items):
            raise ValueError('changed inputs')
        d=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        d.mkdir()
        print(d,flush=True)
        measure([q for rows in items for _,q,_,_ in rows],d)
