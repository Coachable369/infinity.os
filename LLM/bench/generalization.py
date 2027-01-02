"""Post-implementation wording challenge and tenfold error accounting."""
import json
import math
import os
from pathlib import Path
import random
import time
from chat import ROOT,run
from human_hermes import fingerprint

HERE = Path(__file__).parent
OUT = HERE/'results/tenfold'
SEED = 435582


# ------------------------=
# FUNC: comparison
# DESC: Count every skipped answer as an error and distinguish ties at the ceiling.
# ------------------=
def comparison(n,ariaes,hermes):
    if n<1 or not 0<=ariaes<=n or not 0<=hermes<=n:
        raise ValueError('invalid counts')
    a,b = n-ariaes,n-hermes
    return dict(n=n,ariaes=ariaes,hermes=hermes,ariaes_errors=a,hermes_errors=b,
                ratio=round(b/a,3) if a else None,required=n-b//10,
                tenfold=b>0 and a*10<=b)


# ------------------------=
# FUNC: cases
# DESC: Use new words, units, role orders and question structures after freezing model code.
# ------------------=
def cases():
    rng=random.Random(SEED)
    rows=[]
    for group in ('conversion','pricing','fractions','array','route','periodic'):
        slots=list(range(4))*5
        rng.shuffle(slots)
        for i,key in enumerate(slots):
            x,y,z=rng.sample(range(3,103),3)
            if group=='conversion':
                q=[f'A pallet holds {x} bags, each containing {y} marbles. How many marbles in {z} pallets?',
                   f'One reel equals {x} coils. One coil equals {y} loops. Convert {z} reels to loops.'][i%2]
                value=x*y*z
            elif group=='pricing':
                q=[f'I paid {x*y} credits for {x} badges. What would {z} badges cost at the same price per badge?',
                   f'{x} stamps cost {x*y} cents. Price of {z} stamps at that rate?'][i%2]
                value=y*z
            elif group=='fractions':
                q=[f'Take a fifth of {5*x*y}. What do you get?',
                   f'Calculate 3/5 of {5*x*y}.'][i%2]
                value=(1 if i%2==0 else 3)*x*y
            elif group=='array':
                q=[f'There are {x*y} entries numbered starting at 0. Give the maximum index.',
                   f'One-based array of length {x*y}. What is the last index?'][i%2]
                value=x*y-(1-i%2)
            elif group=='route':
                q=[f'I travel {x} steps south, then {y} west, then {z} north. What is my net northward movement?',
                   f'Move {x} south, then {y} west, then {z} north. Manhattan distance?'][i%2]
                value=z-x if i%2==0 else abs(z-x)+y
            else:
                seq=[x,x+y,x+y+z,x+2*y+z,x+2*y+2*z,x+3*y+2*z]
                q=['Find the next term: '+', '.join(map(str,seq))+'.',
                   'What comes next in '+' '.join(map(str,seq))+'?'][i%2]
                value=seq[-1]+z
            step=rng.randrange(1,5)
            choices=rng.sample([value+k*step for k in (-3,-2,-1,1,2,3)],3)
            choices.insert(key,value)
            prompt='Choose one letter. '+q+''.join(f' {name}) {v}' for name,v in zip('ABCD',choices))
            rows.append(dict(group=group,variant=i%2,prompt=prompt,stem=q,choices=choices,key=key))
    if len({r['stem'] for r in rows})!=120:
        raise ValueError('duplicate question')
    return rows


# ------------------------=
# FUNC: measure
# DESC: Measure blind choice accuracy with an Ariaes-only no-options diagnostic.
# ------------------=
def measure(live):
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    rows=cases()
    prompts=[r['prompt'] for r in rows]
    digest=fingerprint(prompts)
    if live:
        from hermes_matrix import forward
        start=time.monotonic()
        logits=forward(prompts)
        ref=dict(build=folder.name,seconds=time.monotonic()-start,sha256=digest,logits=logits)
        (folder/'reference.json').write_text(json.dumps(ref,indent=1)+'\n')
    else:
        ref=json.loads((OUT/'reference.json').read_bytes())
    if digest!=ref['sha256']:
        raise ValueError('reference mismatch')
    for r,logits in zip(rows,ref['logits'],strict=True):
        if len(logits)!=4 or not all(map(math.isfinite,logits)):
            raise ValueError('invalid choice scores')
        r['hermes']=max(range(4),key=logits.__getitem__)
    for mode,field in [('ariaes','prompt'),('open','stem')]:
        results=run('relations-core',[[[r[field]]] for r in rows],quiet=True)
        for r,out in zip(rows,results['rows'],strict=True):
            text=out['reply'].strip() if out['complete'] else ''
            r[mode]=None
            if mode=='ariaes' and text in list('ABCD'):
                r[mode]='ABCD'.index(text)
            elif text.lstrip('-').isdigit() and int(text) in r['choices']:
                r[mode]=r['choices'].index(int(text))
    groups={}
    for group in sorted({r['group'] for r in rows}|{'overall'}):
        part=[r for r in rows if group=='overall' or group==r['group']]
        hits=[sum(r[k]==r['key'] for r in part) for k in ('ariaes','hermes','open')]
        groups[group]=dict(**comparison(len(part),*hits[:2]),open_ariaes=hits[2])
    report=dict(build=folder.name,sha256=digest,hermes_build=ref['build'],groups=groups,trials=rows)
    (folder/'generalization.json').write_text(json.dumps(report,indent=1)+'\n')
    print(folder,groups)


if __name__=='__main__':
    import sys
    measure('--hermes' in sys.argv)
