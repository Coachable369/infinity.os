"""Independent binary probes for inferring transformations, extrapolation and semantic contrasts."""
import json
import os
import random
import sys
from standard import ROOT, SUFFIX, digest, read, seal
from depth import MODEL_SHA
from induction import REVERSE
from human_hermes import measure, fingerprint

SEED=38160925
FORM=dict(mapping=32,extrapolation=32,contrast=24)
LOCK=ROOT/'bench/results/fluid-v1.json'

# ------------------------=
# FUNC: sheets
# DESC: Use longer unseen transformations and sequences, and vocabulary pairs withheld by a stable partition.
# ------------------=
def sheets():
    from meaning_train import graph
    import hashlib
    words,_,links,near,_,opp=graph()
    words=set(words)
    alternatives=[[],[]]
    for a,b in sorted({tuple(sorted(p)) for p in opp}):
        if a==b or a not in words or b not in words or b in links.get(a,()):
            continue
        if hashlib.sha256((a+' '+b).encode()).digest()[0]<32:
            alternatives[1].append((a,b))
    for a in sorted(links):
        for b in sorted(links[a]):
            if a<b and hashlib.sha256((a+' '+b).encode()).digest()[0]<32:
                alternatives[0].append((a,b))
    rng=random.Random(SEED)
    for pool in alternatives:
        rng.shuffle(pool)
    forms=[]
    for _ in range(4):
        rows=[]
        for name,count in FORM.items():
            for i in range(count):
                yes=i%2==0
                swap=i%4>=2
                if name=='mapping':
                    n=rng.randint(7,11)
                    a=rng.sample('abcdefghijklmnopqrstuvwxyz',n)
                    b=rng.sample(sorted(set('abcdefghijklmnopqrstuvwxyz')-set(a)),n)
                    order=rng.sample(range(n),n)
                    x=[a[j] for j in order]
                    y=[b[j] for j in order]
                    if not yes:
                        j,k=rng.sample(range(n),2)
                        y[j],y[k]=y[k],y[j]
                    q=rng.choice(['{} maps to {}. Following that rule, does {} map to {}?',
                                  '{} becomes {}. Under the same rearrangement, does {} become {}?']).format(
                                      *(' '.join(s) for s in [a,x,b,y]))
                elif name=='extrapolation':
                    start=rng.randint(120,580)
                    step,other=rng.sample([j for j in range(-19,20) if abs(j)>6],2)
                    accel=rng.choice([-6,-5,5,6])
                    seq=[]
                    for j in range(rng.randint(10,14)):
                        if i//4%3==0:
                            v=start+j*step
                        elif i//4%3==1:
                            v=start+j*step+accel*j*(j-1)//2
                        else:
                            v=start+(j//2)*(step+other)+(j%2)*step
                        seq.append(v)
                    candidate=seq.pop()+(0 if yes else rng.choice([-3,-1,1,3]))
                    q=rng.choice(['What follows {}. Is it {}?', 'Sequence: {}. Is {} next?']).format(
                        ', '.join(map(str,seq)),candidate)
                else:
                    a,b=alternatives[int(yes)].pop()
                    q=rng.choice(['Are {} and {} opposites?', 'Is {} an antonym of {}?',
                                  'Do {} and {} have opposite meanings?']).format(a,b)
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
    if len(set(prompts))!=352:
        raise ValueError('duplicate prompt')
    return dict(seed=SEED,counts=FORM,keys=[seal(s) for s in items],prompts=fingerprint(prompts),
                policy='Retain all previous scores and coverage per form and mode. At least four more native correct on one new domain per form. Beat the 0.8 weight swap on each new form. No slower resident median.')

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

PROTOCOL_SHA="6384dfbc85fae8d6576ef78b9719990e132ca3cbbc8989b9dd629e5280e98170"
HERMES="20261231T070721149685Z-5494"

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
    path=LOCK.with_name('fluid-hermes.json')
    result=read(path)
    if (digest(path)!='52327ff63196931d0641665154d36907d4f6422960dd6de7702474eb6723a25f'
        or result['sha256']!=read(LOCK)['prompts'] or result['build']!=HERMES or len(result['logits'])!=352):
        raise ValueError('unpaired Hermes trial')
    return [a-b for a,b in result['logits']]
