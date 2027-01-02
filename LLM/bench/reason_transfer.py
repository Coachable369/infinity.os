"""Fixed lexical and compositional probes. Never used to construct training tensors."""
from archive_paths import run_file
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
# Some earlier topics overlap. The new lexical optimizer excludes held-out synonym links.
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

HERMES='20261231T062702090120Z-1815'
PROTOCOL_SHA='a7175ea5e0a19039579f6d3d1619ad758912bacaccb30567e03ec07d6ea89306'

# ------------------------=
# FUNC: locked_forms
# DESC: Bind every paired stimulus and answer to the pre-training protocol.
# ------------------=
def locked_forms():
    forms=sheets()
    if digest(LOCK)!=PROTOCOL_SHA or read(LOCK)!=lock(forms):
        raise ValueError('changed reasoning assessment')
    return forms

# ------------------------=
# FUNC: reference
# DESC: Replay the measured CPU Hermes decisions for the pinned panel.
# ------------------=
def reference():
    path=LOCK.with_name('reason-transfer-hermes.json')
    result=read(path)
    if (digest(path)!='ce62211633bd86636746e1353492bd52e1584aff71b11638e18c83a00fb1584d'
        or result['build']!=HERMES or result['sha256']!=read(LOCK)['prompts'] or len(result['logits'])!=480):
        raise ValueError('changed Hermes evidence')
    return [a-b for a,b in result['logits']]

# ------------------------=
# FUNC: control
# DESC: Use the same native implementation, routing and inputs while replacing only the expert weight bytes.
# ------------------=
def control(parent,candidate,suite=None):
    from standard import BIN, probe
    from cognitive_bank import OFFSET,STRIDE,EXPERTS
    from pathlib import Path
    import tempfile
    from depth import summarize
    before=read(parent/'core.json')
    after=read(candidate/'core.json')
    suite=suite or sys.modules[__name__]
    concepts=after.get('concepts')
    offset=24 if not concepts else 24+8*concepts['reciprocal']
    expected=concepts['routes'] if concepts else after['replay']['updated']+after['expert']['routes']
    if 'fluid' in after:
        offset=20
        expected=after['fluid']['routes']
    if 'structure' in after:
        offset=after['structure']['offset']
        expected=after['structure']['routes']
    if 'walk' in after:
        offset=after['walk']['offset']
        expected=after['walk']['routes']
    first=bytearray((parent/'core.bin').read_bytes())
    last=(candidate/'core.bin').read_bytes()
    if (digest(parent/'core.bin')!=after['parent_sha256'] or digest(candidate/'core.bin')!=after['sha256']
        or (run_file(candidate)).read_bytes()[offset:]!=(run_file(parent)).read_bytes()):
        raise ValueError('unmatched control')
    first[20:52]=last[20:52]
    changed=[j for j in range(EXPERTS) if first[OFFSET+j*STRIDE:OFFSET+(j+1)*STRIDE]!=last[OFFSET+j*STRIDE:OFFSET+(j+1)*STRIDE]]
    if (first[:OFFSET]!=last[:OFFSET] or first[-4:]!=last[-4:] or
        changed!=sorted(expected)):
        raise ValueError('unverified modifications')
    forms=suite.locked_forms()
    with tempfile.TemporaryDirectory(dir=ROOT/'runs') as temp:
        path=Path(temp)/'parent.bin'
        if sys.platform=='darwin':
            import subprocess
            subprocess.run(['cp','-c',parent/'core.bin',path],check=True)
            with path.open('r+b') as f:
                f.seek(20)
                f.write(first[20:52])
        else:
            path.write_bytes(first)
        pin=digest(path)
        import hashlib
        if pin!=hashlib.sha256(first).hexdigest():
            raise ValueError('control changed')
        values=probe([BIN/'assess',run_file(candidate),path,pin],'binary',[q for s in forms for _,q,_,_ in s],1)
    n=sum(suite.FORM.values())
    return dict(parent=before['sha256'],control=pin,changed=changed,margins=values,
                scores=[summarize(s,values[i*n:(i+1)*n],suite.FORM) for i,s in enumerate(forms)])

# ------------------------=
# FUNC: validate_control
# DESC: Require replicated improvement with both the original runtime and the matched weight swap.
# ------------------=
def validate_control(report,parent,suite=None):
    from depth import summarize
    control=report['weight_control']
    bank=report['bank']
    key='concepts' if suite else 'composition'
    expected=sorted(bank['concepts']['routes'] if suite else bank['replay']['updated']+bank['expert']['routes'])
    if suite and suite.__name__=='fluid_transfer':
        key='fluid_transfer'
        expected=sorted(bank['fluid']['routes'])
    if suite and suite.__name__=='structure_transfer':
        key='structure_transfer'
        expected=sorted(bank['structure']['routes'])
    if suite and suite.__name__=='path_transfer':
        key='path_transfer'
        expected=sorted(bank['walk']['routes'])
    suite=suite or sys.modules[__name__]
    forms=suite.locked_forms()
    counts=suite.FORM
    n=sum(counts.values())
    if (control['parent']!=parent['bank'] or control['changed']!=expected
        or len(set(expected))!=len(expected) or not expected
        or len(control['margins'])!=len(forms)*n):
        raise ValueError('invalid parent weight control')
    for i,(rows,trial,scores) in enumerate(zip(forms,report[key]['forms'],control['scores'],strict=True)):
        before=trial['scores']['before_unassisted']
        after=trial['scores']['after_unassisted']
        if (summarize(rows,control['margins'][i*n:(i+1)*n],counts)!=scores
            or max(after[k]['correct']-before[k]['correct'] for k in counts)<4
            or sum(after[k]['correct']-scores[k]['correct'] for k in counts)<=0):
            raise ValueError('insufficient replicated trained gain')
