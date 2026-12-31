"""Locked transfer probes written after the first battery. No fitting on these trials."""
import json
import os
import random
import sys
from pathlib import Path
from battery import prompt
from expanded import CACHE, collect

PAIRS = """brave courageous cowardly|tame domesticated wild|smooth even rough|generous charitable stingy
legal lawful illegal|joyful happy miserable|shallow superficial deep|fortunate lucky unlucky
rapidly quickly slowly|innocent guiltless guilty|humble modest arrogant|joy delight sorrow
admit acknowledge deny|cease stop continue|unite join divide|succeed prevail fail
protect guard attack|depart exit enter|advance progress retreat|enlarge expand contract"""
GROUPS = dict(fish='salmon cod carp trout tuna perch',
              insect='beetle ant wasp fly moth cricket',
              reptile='snake iguana turtle lizard alligator crocodile',
              furniture='table couch chair bed desk cabinet',
              planet='Mars Venus Jupiter Mercury Saturn Neptune',
              dog='beagle terrier poodle collie spaniel retriever',
              vegetable='cabbage carrot broccoli celery lettuce spinach',
              sport='tennis baseball soccer hockey golf rugby')


# ------------------------=
# FUNC: probes
# DESC: Vary vocabulary, question structure, edge direction and proof depth independently of the model.
# ------------------=
def probes():
    rng = random.Random(68104)
    cases = []
    for i,triple in enumerate(PAIRS.replace('\n','|').split('|')):
        word,syn,ant = triple.split()
        distract = rng.sample('woven smoky snowy aquatic indoor ceramic velvet woolen'.split(),2)
        cases.extend([('verbal',0,f'Pick the nearest synonym of {word}.',syn,[ant,*distract]),
                      ('verbal',1,f'Which choice is contrary in meaning to {word}?',ant,[syn,*distract])])
    for i in range(40):
        g,h,j,k = rng.sample(list(GROUPS),4)
        a,b,c = rng.sample(GROUPS[g].split(),3)
        d,e = rng.sample(GROUPS[h].split(),2)
        q,ans,other = [
            (f'{d} is to {h} as {a} is to which category?',g,[h,j,k]),
            (f'Find a single category covering {b}, {a} and {c}.',g,[h,j,k]),
            ('Which one is the outlier in this set?',d,[a,b,c]),
            (f'Find two of the same kind, much like {a} and {b}.',f'{d} and {e}',
             [f'{a} and {d}',f'{b} and {e}',f'{c} and {d}'])
        ][i%4]
        cases.append(('abstract',i%4,q,ans,other))
        seq = rng.sample('Alix Zuri Pia Ira Leonor Troy Silas Mo Niko Bly Tess Jo Paz Ev Bo'.split(),5+i%5)
        if i%4!=3:
            hi,lo,top,bottom = [('earlier','later','earliest','latest'),
                                 ('higher','lower','highest','lowest'),
                                 ('stronger','weaker','strongest','weakest')][i%4]
            edges = [f'{l} is {hi} than {r}.' if rng.randrange(2) else f'{r} is {lo} than {l}.'
                     for l,r in zip(seq,seq[1:])]
            rng.shuffle(edges)
            want,ans = (top,seq[0]) if i%2 else (bottom,seq[-1])
            q = ' '.join(edges)+f' Of this group, which is {want}?'
            other = rng.sample([v for v in seq if v!=ans],3)
        else:
            u,v,w,x,y = seq[:5]
            q = f'All {u} are {v}. No {w} are {x}. All {v} are {w}. All {y} are {x}. Select the necessary conclusion.'
            ans = f'No {y} are {u}'
            other = [f'No {u} are {w}',f'Some {y} are {u}',f'All {w} are {u}']
        cases.append(('deduction_induction',i%4,q,ans,other))
    items = []
    for group in ('verbal','abstract','deduction_induction'):
        keys = list(range(4))*10
        rng.shuffle(keys)
        for name,family,q,ans,other in cases:
            if name!=group:
                continue
            key = keys.pop()
            rng.shuffle(other)
            other.insert(key,ans)
            items.append(dict(group=group,family=family,question=q,choices=other,key=key))
    rng.shuffle(items)
    assert len({prompt(r) for r in items})==120 and all(len(set(r['choices']))==4 for r in items)
    return items


# ------------------------=
# FUNC: main
# DESC: Score both systems on the unseen challenge without altering the main benchmark.
# ------------------=
def main():
    CACHE.mkdir(parents=True,exist_ok=True)
    items = probes()
    if '--recorded' in sys.argv:
        source = Path(__file__).parent/'results/relations/novel.json'
        prior = json.loads(source.read_bytes())['trials']
        if [prompt(r) for r in prior] != [prompt(r) for r in items]:
            raise ValueError('unmatched inputs')
        references = [r['hermes_logits'] for r in prior]
    else:
        from hermes_matrix import forward
        references = forward([prompt(r) for r in items])
    for r,logits in zip(items,references,strict=True):
        r['hermes_logits'] = logits
        r['hermes'] = max(range(4),key=logits.__getitem__)
    collect(items,'relations-core')
    scores = {}
    for group in sorted({r['group'] for r in items}):
        part = [r for r in items if r['group']==group]
        scores[group] = {mode:sum(r[mode]==r['key'] for r in part) for mode in ('relations-core','hermes')}
    print(scores)
    folder = Path(__file__).resolve().parents[1]/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True,exist_ok=True)
    (folder/'novel.json').write_text(json.dumps(dict(build=os.environ['INFINITY_BUILD_ID'],scores=scores,
                                                      trials=items),indent=2)+'\n')


if __name__=='__main__':
    main()
