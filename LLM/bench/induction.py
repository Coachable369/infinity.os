"""Preregistered extensions to depth v1. No optimizer imports this file."""
import json
import os
import random
import sys
from standard import ROOT, read, seal, digest, SUFFIX
from depth import vocabulary, SEED, MODEL_SHA
from human_hermes import measure, fingerprint
from handwriting import digits, FILES

COUNTS=dict(semantics=24,abstract=32,handwriting=40)
LOCK=ROOT/'bench/results/induction-v1.json'
RANDOM=495431107
REVERSE=' A) No B) Yes. Answer A or B.'

# ------------------------=
# FUNC: pattern
# DESC: Match multiplicities in hard negatives but change the partition of symbol positions.
# ------------------=
def pattern(rng,positive,seen):
    while True:
        n=rng.randint(7,10)
        k=rng.randint(3,5)
        left=list(range(k))+rng.choices(range(k),k=n-k)
        rng.shuffle(left)
        key=tuple(left.index(x) for x in left)
        if key in seen:
            continue
        seen.add(key)
        right=left.copy()
        if not positive:
            while tuple(right.index(x) for x in right)==key:
                rng.shuffle(right)
        symbols=rng.sample('abcdefghijklmnopqrstuvwxyz',2*k)
        a=' '.join(symbols[x] for x in left)
        b=' '.join(symbols[x+k] for x in right)
        return rng.choice(['Do {} and {} have the same repetition pattern?',
                           'Can one-to-one renaming turn {} into {}?',
                           'Do {} and {} match under a bijection?']).format(a,b)

# ------------------------=
# FUNC: sheets
# DESC: Use only unused pairs, balanced handwritten classes and novel symbol structures.
# ------------------=
def sheets():
    pools=vocabulary()
    order=random.Random(SEED)
    for p in pools:
        order.shuffle(p)
        del p[-96:]
    rng=random.Random(RANDOM)
    for p in pools:
        rng.shuffle(p)
    x,y=digits('t10k')
    ids=[rng.sample([j for j,t in enumerate(y) if t==i],16) for i in range(10)]
    result=[]
    seen=set()
    for _ in range(4):
        rows=[]
        for group,count in COUNTS.items():
            for i in range(count):
                positive=i%2==0
                swap=i%4>=2
                if group=='abstract':
                    q=pattern(rng,positive,seen)
                elif group=='semantics':
                    a,b=pools[int(positive)].pop()
                    q=rng.choice(['Are {} and {} close in meaning?', 'Is {} similar in meaning to {}?',
                                  'Could {} and {} have similar meanings?']).format(a,b)
                else:
                    label=i//4
                    idx=ids[label].pop()
                    pixels='/'.join(''.join(format(v,'x') for v in row) for row in x[idx])
                    other=(label+rng.randrange(1,10))%10
                    a,b=(label,other) if positive else (other,label)
                    q=f'Handwritten digit, hex pixels 0 black f white: {pixels}? A) {a} B) {b}. Answer A or B.'
                    rows.append((group,q,int(positive),label))
                    continue
                rows.append((group,q+(REVERSE if swap else SUFFIX),int(positive!=swap),int(positive)))
        rng.shuffle(rows)
        result.append(rows)
    return result

# ------------------------=
# FUNC: lock
# DESC: Bind score rules and ordered stimuli before training, retaining legacy checks.
# ------------------=
def lock(forms):
    prompts=[q for rows in forms for _,q,_,_ in rows]
    if len(set(prompts))!=384:
        raise ValueError('incomplete forms')
    return dict(seed=RANDOM,counts=COUNTS,images=FILES['t10k-images-idx3-ubyte'],
                keys=[seal(rows) for rows in forms],prompts=fingerprint(prompts),
                policy='Preserve every depth v1 and legacy check. No domain or coverage losses. Require four additional correct native answers per form in at least one domain. No slower resident median.')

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

HERMES='20261231T055430481081Z-97782'
PROTOCOL_SHA='5c3caa08e2e382298bb46e9bc2a4ac59a29fcedf2f15bc84375c664a42114d82'
FORM=COUNTS

# ------------------------=
# FUNC: locked_forms
# DESC: Recompute every image, prompt and answer key against the pre-training commitment.
# ------------------=
def locked_forms():
    result=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or lock(result)!=read(LOCK):
        raise ValueError('changed induction forms')
    return result

# ------------------------=
# FUNC: reference
# DESC: Bind recorded CPU Hermes decisions to the identical ordered prompts.
# ------------------=
def reference():
    path=LOCK.with_name('induction-hermes.json')
    if digest(path)!='d120c1e077e067db244e9f2b20eeec52a7096a54a711dea7951fc8f02b6a959f':
        raise ValueError('Hermes evidence drift')
    data=read(path)
    if data['build']!=HERMES or data['sha256']!=read(LOCK)['prompts'] or len(data['logits'])!=384:
        raise ValueError('wrong comparison')
    return [a-b for a,b in data['logits']]
