"""Paired out-of-distribution forms, fixed before fitting the new experts."""
import json
import os
import random
import sys
from standard import ROOT, SUFFIX, digest, read, seal
from induction import REVERSE
from human_hermes import measure, fingerprint
from depth import MODEL_SHA

SEED=81318419
FORM=dict(set_rule=32,semantic_choice=24,category_transfer=24)
LOCK=ROOT/'bench/results/concept-v1.json'
# Each group supplies prototypes and held-out examples. Never imported by training.
GROUPS="""kangaroo rabbit deer elephant squirrel monkey bear giraffe
jacket coat skirt sweater trousers shirt dress blouse
blue yellow purple red green pink white orange
cheese yogurt milk butter cream curd cheddar mozzarella
pistol rifle cannon shotgun revolver musket gun firearm
hurricane tornado cyclone storm thunderstorm blizzard typhoon tempest
sofa stool armchair couch bed desk chair table
ruby diamond emerald sapphire opal garnet topaz amethyst
teapot saucer mug cup bowl plate spoon fork
sparrow robin pigeon parrot raven duck goose swan
python cobra lizard turtle crocodile snake gecko alligator
tennis baseball football cricket golf hockey basketball soccer
cabbage beet cucumber broccoli spinach lettuce onion carrot
dollar peso yen euro yuan rupee franc pound
doctor engineer lawyer dentist nurse professor accountant teacher
trout cod tuna salmon herring shark sardine bass
airport harbor station terminal depot port runway dock
truck car taxi train van bus bicycle motorcycle
hammer saw drill wrench screwdriver chisel pliers axe
forest jungle desert beach meadow valley mountain island
"""
# ------------------------=
# FUNC: operation
# DESC: Use ordinary set algebra as an independent reference on nonempty Venn cells.
# ------------------=
def operation(a,b,i):
    return [a|b,a&b,a-b,b-a,a^b][i]

# ------------------------=
# FUNC: sheets
# DESC: Larger sets, independently authored groups, held synonym pairs and balanced response orientations.
# ------------------=
def sheets():
    from meaning_train import graph
    from reason_transfer import locked_forms as previous
    rng=random.Random(SEED)
    groups=[line.split() for line in GROUPS.splitlines()]
    _,_,links,near,held,_=graph()
    previous_words={w for s in previous() for k,q,_,_ in s if k=='definition'
                    for w in q.partition('?')[0].split()}
    pairs=sorted({tuple(sorted((x,y))) for x,y in held if x not in previous_words and y not in previous_words and x!=y})
    rng.shuffle(pairs)
    forms=[]
    for _ in range(4):
        rows=[]
        for name,count in FORM.items():
            for i in range(count):
                yes=i%2==0
                swap=i%4>=2
                if name=='set_rule':
                    left,right=rng.sample(range(5),2)
                    clauses=[]
                    for op in (left,left if yes else right):
                        items=rng.sample('ABCDEFGHIJKLMNOPQRSTUVWXYZ',rng.randint(10,13))
                        u,v=sorted(rng.sample(range(2,len(items)-1),2))
                        a,b=set(items[:v]),set(items[u:])
                        c=operation(a,b,op)
                        x,y,z=[' '.join(rng.sample(sorted(s),len(s))) for s in (a,b,c)]
                        clauses.append(f'{{{x}}} and {{{y}}} give {{{z}}}')
                    q='. '.join(clauses)+'. Is the same set rule used?'
                elif name=='category_transfer':
                    a,b=rng.sample(groups,2)
                    p,r,s,t=rng.sample(a,4)
                    if not yes:
                        t=rng.choice(b)
                    q=f'Does {t} fit the category of {p}, {r} and {s}?'
                else:
                    a,b=pairs.pop()
                    while True:
                        c=pairs.pop()[0]
                        if c not in (a,b) and c not in links.get(a,()) and c not in near.get(a,()):
                            break
                    x,y=(b,c) if yes else (c,b)
                    q=f'Is {a} closer in meaning to {x} than to {y}?'
                rows.append((name,q+(REVERSE if swap else SUFFIX),int(yes!=swap),int(yes)))
        rng.shuffle(rows)
        forms.append(rows)
    return forms

# ------------------------=
# FUNC: lock
# DESC: Commit to item order, scoring policy, independent reference and response keys.
# ------------------=
def lock(items):
    prompts=[q for rows in items for _,q,_,_ in rows]
    if len(set(prompts))!=320:
        raise ValueError('duplicate prompt')
    return dict(seed=SEED,counts=FORM,keys=[seal(s) for s in items],prompts=fingerprint(prompts),
                policy='Retain all previous scores and coverage per form and mode. At least four more native correct on one new domain per form. Beat the 0.7 weight swap on each new form. No slower resident median.')

if __name__=='__main__':
    items=sheets()
    if sys.argv[1:]==['lock']:
        with LOCK.open('x') as f:
            f.write(json.dumps(lock(items),indent=2)+'\n')
    elif sys.argv[1:]==['hermes']:
        from hermes_matrix import MODEL
        if read(LOCK)!=lock(items) or digest(ROOT.parent/MODEL)!=MODEL_SHA:
            raise ValueError('unmatched inputs')
        d=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        d.mkdir()
        print(d,flush=True)
        measure([q for s in items for _,q,_,_ in s],d)

PROTOCOL_SHA='54793ee4350740c0e27cafd2e07b99e7738b02eb9392cef663d4a218dd09c2e8'
HERMES='20261231T065027638465Z-3739'

# ------------------------=
# FUNC: locked_forms
# DESC: Reconstruct and check every key and prompt against the preregistration.
# ------------------=
def locked_forms():
    items=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or lock(items)!=read(LOCK):
        raise ValueError('changed transfer forms')
    return items

# ------------------------=
# FUNC: reference
# DESC: Match the frozen local CPU run to the committed input order.
# ------------------=
def reference():
    path=LOCK.with_name('concept-hermes.json')
    result=read(path)
    if (digest(path)!='3401d25c43cec6ffb10908dc41ccd091faea5632123afc935fecd15015588de2'
        or result['sha256']!=read(LOCK)['prompts'] or result['build']!=HERMES or len(result['logits'])!=320):
        raise ValueError('unpaired Hermes trial')
    return [a-b for a,b in result['logits']]
