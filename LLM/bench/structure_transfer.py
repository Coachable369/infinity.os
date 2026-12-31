"""Long-range order transfer. No training examples or solver imports."""
import json
import os
import random
import sys
from standard import ROOT, SUFFIX, digest, read, seal
from depth import MODEL_SHA
from induction import REVERSE
from human_hermes import measure, fingerprint

SEED=517729221
FORM=dict(ordinal=32,contour=32)
LOCK=ROOT/'bench/results/structure-v1.json'

# ------------------------=
# FUNC: sheets
# DESC: Preserve adjacent directions in hard ordinal negatives and change magnitudes in contour positives.
# ------------------=
def sheets():
    rng=random.Random(SEED)
    forms=[]
    for _ in range(4):
        rows=[]
        for group,n in FORM.items():
            for i in range(n):
                yes=i%2==0
                swap=i%4>=2
                size=rng.randint(10,16)
                a=rng.sample(range(100,950),size)
                levels=sorted(rng.sample(range(1100,4600),size))
                b=[levels[sorted(a).index(x)] for x in a]
                if group=='ordinal':
                    if not yes:
                        j=rng.choice([j for j in range(size-1) if abs(b.index(levels[j])-b.index(levels[j+1]))>1])
                        x,y=b.index(levels[j]),b.index(levels[j+1])
                        b[x],b[y]=b[y],b[x]
                    rule=rng.choice(['relative order','rank pattern','ordering of values'])
                else:
                    b=[rng.randint(1000,3000)]
                    bad=None if yes else rng.randrange(1,size)
                    for j in range(1,size):
                        b.append(b[-1]+rng.randint(1,55)*(1 if (a[j]>a[j-1])!=(j==bad) else -1))
                    rule=rng.choice(['ups and downs','rise and fall pattern','successive directions'])
                x,y=[', '.join(map(str,v)) for v in (a,b)]
                q=rng.choice([f'Do {x} and {y} have the same {rule}?',f'Compare {x} with {y}. Do they share the same {rule}?'])
                rows.append((group,q+(REVERSE if swap else SUFFIX),int(yes!=swap),int(yes)))
        rng.shuffle(rows)
        forms.append(rows)
    return forms

# ------------------------=
# FUNC: lock
# DESC: Bind the new forms, the minimum index gain and the existing regression policy before training.
# ------------------=
def lock(items):
    prompts=[q for rows in items for _,q,_,_ in rows]
    if len(set(prompts))!=256:
        raise ValueError('duplicate prompt')
    return dict(seed=SEED,counts=FORM,keys=[seal(s) for s in items],prompts=fingerprint(prompts),
                policy='Require +10 on the frozen volunteer index, all legacy gates, +4 correct on one new domain per form, and a gain against the parent weight control on every form.')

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

PROTOCOL_SHA='7d74ec6c33abcbe32fe30f4183756c4fc4e5e3d05d6ae72a55f86109db09225f'
HERMES='20261231T072555981965Z-7456'

# ------------------------=
# FUNC: locked_forms
# DESC: Reject a changed protocol, stimulus or ordering.
# ------------------=
def locked_forms():
    items=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or lock(items)!=read(LOCK):
        raise ValueError('changed transfer forms')
    return items

# ------------------------=
# FUNC: reference
# DESC: Replay the CPU Hermes observations only for the exact committed input order.
# ------------------=
def reference():
    path=LOCK.with_name('structure-hermes.json')
    result=read(path)
    if (digest(path)!='f3dd1f97536935e3312a690437f02145a4fec0d68dbdc45bb51bbb63b85824e7'
        or result['sha256']!=read(LOCK)['prompts'] or result['build']!=HERMES or len(result['logits'])!=256):
        raise ValueError('unpaired Hermes trial')
    return [a-b for a,b in result['logits']]
