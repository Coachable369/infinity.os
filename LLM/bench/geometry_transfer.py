"""Held-out spatial and language transfer. Never imported by the optimizer."""
import json
import os
import random
import sys
import numpy as np
from standard import ROOT, seal, read, digest, SUFFIX
from depth import vocabulary, SEED, MODEL_SHA
from induction import REVERSE, RANDOM
from human_hermes import measure, fingerprint

FORM=dict(silhouette=24,folding=24,paraphrase=6,ordering=24)
LOCK=ROOT/'bench/results/geometry-v1.json'
SALT=6107831509

# ------------------------=
# FUNC: canonical
# DESC: Enumerate four rotations, retaining handedness and removing translation.
# ------------------=
def canonical(cells):
    variants=[]
    for _ in range(4):
        x,y=map(min,zip(*cells))
        variants.append(tuple(sorted((i-x,j-y) for i,j in cells)))
        cells=[(j,-i) for i,j in cells]
    return min(variants)

# ------------------------=
# FUNC: nets
# DESC: Independently unfold the cube by growing planar spanning trees over its six face normals.
# ------------------=
def nets():
    basis=np.eye(3,dtype=int)
    frontier=[{(0,0):tuple(map(tuple,basis))}]
    for _ in range(5):
        unique={}
        for state in frontier:
            used={v[2] for v in state.values()}
            for (i,j),(u,v,n) in state.items():
                for direction,axis in enumerate((u,v)):
                    for step in (-1,1):
                        p=(i+step,j) if direction==0 else (i,j+step)
                        face=tuple(s*step for s in axis)
                        if p in state or face in used:
                            continue
                        frame=[u,v,face]
                        frame[direction]=tuple(-step*s for s in n)
                        other={**state,p:tuple(frame)}
                        unique[canonical(other)]=other
        frontier=unique.values()
    legal=set(unique)
    shapes={((0,0),)}
    for _ in range(5):
        shapes={canonical([*s,p]) for s in shapes for x,y in s for p in
                ((x-1,y),(x+1,y),(x,y+1),(x,y-1)) if p not in s}
    if len(shapes)!=60 or len(legal)!=20:
        raise ValueError('incorrect hexomino inventory')
    return [sorted(shapes-legal),sorted(legal)]

# ------------------------=
# FUNC: paint
# DESC: Rotate and place connected polyominoes at independently sampled offsets.
# ------------------=
def paint(shape,size,rng):
    a=np.zeros((size,size),dtype=np.uint8)
    x,y=np.array(shape).T
    a[y+rng.randrange(size-max(y)),x+rng.randrange(size-max(x))]=1
    return '/'.join(''.join(map(str,row)) for row in np.rot90(a,rng.randrange(4)))

# ------------------------=
# FUNC: sheets
# DESC: Exclude both earlier lexical panels and generate new chiral objects without mirrored positives.
# ------------------=
def sheets():
    rng=random.Random(SALT)
    pools=vocabulary()
    first,second=random.Random(SEED),random.Random(RANDOM)
    for pool in pools:
        first.shuffle(pool)
        del pool[-96:]
        second.shuffle(pool)
        del pool[-48:]
        rng.shuffle(pool)
    legal=nets()
    seen=set()
    results=[]
    for form in range(4):
        rows=[]
        for group,n in FORM.items():
            for i in range(n):
                positive=i%2==0
                swap=(i+2*form)%4>=2
                if group=='silhouette':
                    size=rng.randrange(8,13)
                    while True:
                        shape={(0,0)}
                        count=rng.randint(8,15)
                        while len(shape)<count:
                            x,y=rng.choice(sorted(shape))
                            dx,dy=rng.choice([(1,0),(-1,0),(0,1),(0,-1)])
                            shape.add((x+dx,y+dy))
                        a=canonical(shape)
                        b=canonical([(-x,y) for x,y in shape])
                        if a!=b and not seen.intersection((a,b)) and max(map(max,a))<size:
                            seen.update((a,b))
                            break
                    left=paint(a,size,rng)
                    right=paint(a if positive else b,size,rng)
                    q=rng.choice(['Can rotation and translation align {} with {}?',
                                  'Do these silhouettes match after shifting and turning without flipping? {} vs {}?',
                                  'Are {} and {} congruent using only translations and quarter turns?']).format(left,right)
                elif group=='folding':
                    a=paint(rng.choice(legal[int(positive)]),rng.randrange(7,13),rng)
                    q=rng.choice(['Does this net fold into a cube? {}?',
                                  'Can these squares form a closed cube without overlap? {}?',
                                  'Is {} a valid cube net?']).format(a)
                elif group=='ordering':
                    names=rng.sample('Ada Ben Cy Dot Eli Fay Gus Hal Ivy Jay Kim Lee May Nat Ora Pip Rae Sam Tom Val'.split(),rng.randrange(4,8))
                    more,less=rng.choice([('older','younger'),('taller','shorter'),('heavier','lighter'),('faster','slower')])
                    facts=[f'{a} is {more} than {b}' if rng.randrange(2) else f'{b} is {less} than {a}' for a,b in zip(names,names[1:])]
                    rng.shuffle(facts)
                    a,b=rng.choice([(x,y) for j,x in enumerate(names) for y in names[j+2:]])
                    reverse=bool(rng.randrange(2))
                    if reverse:
                        a,b=b,a
                    q='. '.join(facts)+f'. Is {a} {more if positive!=reverse else less} than {b}?'
                else:
                    a,b=pools[int(positive)].pop()
                    q=rng.choice(['Would you call "{}" and "{}" near-synonyms?',
                                  'In ordinary usage, do {} and {} express similar ideas?',
                                  'Could the word {} roughly mean {}?']).format(a,b)
                rows.append((group,q+(REVERSE if swap else SUFFIX),int(positive!=swap),int(positive)))
        rng.shuffle(rows)
        results.append(rows)
    return results

# ------------------------=
# FUNC: lock
# DESC: Commit ordered inputs and response keys without changing the reference cohort or scoring.
# ------------------=
def lock(items):
    prompts=[q for rows in items for _,q,_,_ in rows]
    if len(set(prompts))!=312:
        raise ValueError('duplicate trial')
    return dict(seed=SALT,counts=FORM,keys=[seal(rows) for rows in items],prompts=fingerprint(prompts),
                policy='All 0.5 checks plus per-form domain accuracy and coverage. Gain >=4 native answers per form. No slower resident median.')

if __name__=='__main__':
    items=sheets()
    meta=lock(items)
    if sys.argv[1:]==['lock']:
        with LOCK.open('x') as f:
            f.write(json.dumps(meta,indent=2)+'\n')
    elif sys.argv[1:]==['hermes']:
        from hermes_matrix import MODEL
        if digest(ROOT.parent/MODEL)!=MODEL_SHA or read(LOCK)!=meta:
            raise ValueError('drift')
        d=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        d.mkdir()
        print(d,flush=True)
        measure([q for rows in items for _,q,_,_ in rows],d)

HERMES='20261231T060848844947Z-99681'
PROTOCOL_SHA='f392e81bc153172b8385096067cf0409c7df271771dd4f4383ff12906a195f59'

# ------------------------=
# FUNC: locked_forms
# DESC: Recreate all keys and reject any change from the original four-form commitment.
# ------------------=
def locked_forms():
    items=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or lock(items)!=read(LOCK):
        raise ValueError('spatial and verbal protocol drift')
    return items

# ------------------------=
# FUNC: reference
# DESC: Authenticate Hermes margins recorded before candidate training on exactly the same prompts.
# ------------------=
def reference():
    path=LOCK.with_name('geometry-hermes.json')
    if digest(path)!='76d3ea6587d3bcbf8ab5d48a48a77c027cb97ae11899ce72c2e63be25106ce5d':
        raise ValueError('changed Hermes observations')
    result=read(path)
    if result['sha256']!=read(LOCK)['prompts'] or result['build']!=HERMES or len(result['logits'])!=312:
        raise ValueError('unpaired Hermes trial')
    return [a-b for a,b in result['logits']]
