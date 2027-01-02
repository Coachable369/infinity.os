"""Four fixed extension forms. Only the evaluator reads SimLex or the rotation keys."""
from archive_paths import run_file
import csv
import itertools
import json
import os
import random
import sys
from pathlib import Path

from standard import ROOT, BIN, SUFFIX, digest, read, seal, probe, pick, lexical, panel
from human_hermes import fingerprint, measure

SOURCE = Path('build/ariaes/simlex.tsv')
SHA = '065b7f0406494d7daece5b51b38d67f34801fb3e130c319e533fea7661875b73'
LOCK = ROOT/'bench/results/depth-v1.json'
SEED = 840273616359
FORM = dict(verbal=48,solid=32)

# ------------------------=
# FUNC: vocabulary
# DESC: Exclude supervised edges in either direction, development links and earlier verbal tasks.
# ------------------=
def vocabulary():
    from meaning_train import graph
    from reason_train import LINKS, TOPICS, curriculum
    from view_compare import challenges
    from form import PAIRS, ALTERNATE
    if digest(SOURCE)!=SHA:
        raise ValueError('unverified SimLex input')
    _,_,links,near,held,opp=graph()
    forbidden={tuple(sorted((a,b))) for a,b in held+opp}
    old=[q for g,q,_ in challenges() if g=='verbal']
    old.extend(q for t in panel()[0] if t.section in ('V','pairs') for q in t.prompts)
    old.extend(q for q,*_ in curriculum()['meaning'])
    old.extend((PAIRS+'\n'+ALTERNATE).splitlines())
    for terms in [*LINKS,*TOPICS,*[q.lower().split('?')[0].split() for q in old]]:
        forbidden.update(tuple(sorted(p)) for p in itertools.combinations(terms,2))
    pools=[[],[]]
    with SOURCE.open() as f:
        for row in csv.DictReader(f,delimiter='\t'):
            a,b=row['word1'],row['word2']
            key=tuple(sorted((a,b)))
            value=float(row['SimLex999'])
            if key in forbidden or b in links.get(a,()) or b in near.get(a,()) or 3<value<7:
                continue
            forbidden.add(key)
            pools[int(value>=7)].append((a,b))
    return pools

# ------------------------=
# FUNC: rotate
# DESC: Enumerate orientation-preserving lattice rotations independently of the native model.
# ------------------=
def rotate(points):
    for p in itertools.permutations(range(3)):
        parity=(-1)**sum(a>b for a,b in itertools.combinations(p,2))
        for x,y in itertools.product((-1,1),repeat=2):
            rows=[tuple(v[i]*s for i,s in zip(p,(x,y,x*y*parity))) for v in points]
            start=list(map(min,zip(*rows)))
            yield tuple(sorted(tuple(t-u for t,u in zip(v,start)) for v in rows))

# ------------------------=
# FUNC: objects
# DESC: Grow disjoint test objects and verify chiral mirrors and equal-size distractors exhaustively.
# ------------------=
def objects(rng,seen,n):
    while True:
        cells={(0,0,0)}
        while len(cells)<n:
            p=list(rng.choice(sorted(cells)))
            p[rng.randrange(3)]+=rng.choice([-1,1])
            cells.add(tuple(p))
        variants=list(rotate(cells))
        mirror=list(rotate([(-x,y,z) for x,y,z in cells]))
        if min(variants)==min(mirror) or min(variants) in seen or min(mirror) in seen:
            continue
        seen.update([min(variants),min(mirror)])
        return variants,mirror

# ------------------------=
# FUNC: encode
# DESC: Randomize origin and cell order without changing the occupancy set.
# ------------------=
def encode(rng,shape):
    rows=list(rng.choice(shape))
    rng.shuffle(rows)
    offset=[rng.randrange(3) for _ in range(3)]
    return ';'.join(','.join(str(a+b) for a,b in zip(row,offset)) for row in rows)

# ------------------------=
# FUNC: forms
# DESC: Counterbalance labels and option order independently within each family on each form.
# ------------------=
def forms():
    rng=random.Random(SEED)
    pools=vocabulary()
    for pool in pools:
        rng.shuffle(pool)
    seen=set()
    result=[]
    for _ in range(4):
        rows=[]
        for group,size in FORM.items():
            for i in range(size):
                positive=i%2==0
                swap=i%4>=2
                if group=='verbal':
                    a,b=pools[int(positive)].pop()
                    template=rng.choice(['Are {} and {} similar in meaning?', 'Does {} mean roughly the same as {}?',
                                         'Is {} close in meaning to {}?', 'Do {} and {} have similar meanings?'])
                    q=template.format(a,b)
                else:
                    n=rng.randint(8,13)
                    obj,mirror=objects(rng,seen,n)
                    other=obj if positive else mirror if i%8 in (1,3) else objects(rng,seen,n)[0]
                    q=f'Can rotation and translation align these voxel sets (x,y,z) without reflection? {encode(rng,obj)} vs {encode(rng,other)}?'
                suffix=SUFFIX if not swap else ' A) No B) Yes. Answer A or B.'
                rows.append((group,q+suffix,int(positive!=swap),int(positive)))
        rng.shuffle(rows)
        result.append(rows)
    return result

# ------------------------=
# FUNC: manifest
# DESC: Bind keys, inputs, minimum gains and source to the published protocol before inference.
# ------------------=
def manifest(sheets):
    questions=[q for rows in sheets for _,q,_,_ in rows]
    if len(set(questions))!=320:
        raise ValueError('duplicate or missing prompts')
    return dict(protocol=1,seed=SEED,source=SHA,forms=[seal(x) for x in sheets],
                prompts=fingerprint(questions),counts=FORM,minimum_gain=4,
                policy='Keep every legacy and extension domain and coverage in all modes. Gain >=4 in a native domain per expanded form. No slower median.')

if __name__=='__main__':
    sheets=forms()
    meta=manifest(sheets)
    if sys.argv[1:] == ['lock']:
        with LOCK.open('x') as f:
            json.dump(meta,f,indent=2)
            f.write('\n')
    elif sys.argv[1:] == ['hermes']:
        from hermes_matrix import MODEL
        if read(LOCK)!=meta:
            raise ValueError('form drift')
        folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        folder.mkdir()
        print(folder,flush=True)
        (folder/'lock.json').write_text(json.dumps(dict(model=digest(ROOT.parent/MODEL),protocol=seal(meta),device='cpu')))
        measure([q for rows in sheets for _,q,_,_ in rows],folder)

HERMES='20261231T054149151089Z-96597'
MODEL_SHA='91776fe0f6cd7483d9d5e06162fdd1f8f0262c15ced269791b4d96a655e8a5a2'
PROTOCOL_SHA='e0c7e1d5fd4f7773e4eb19e25416d9ee461079f9ca70b41b911cb10c4ce730a5'
MODES=('unassisted','assisted','augmented')

# ------------------------=
# FUNC: reference
# DESC: Replay the exact pinned CPU Hermes observations even after a local runs cleanup.
# ------------------=
def reference():
    path=LOCK.with_name('depth-hermes.json')
    if digest(path)!='730a5cad5c3f25f0f16892f2d9c19d86012ec33a768e6ded8e020dc6a1544f9e':
        raise ValueError('Hermes evidence drift')
    raw=read(path)
    if raw['build']!=HERMES or raw['sha256']!=read(LOCK)['prompts'] or len(raw['logits'])!=320:
        raise ValueError('unpaired Hermes run')
    return [a-b for a,b in raw['logits']]

# ------------------------=
# FUNC: summarize
# DESC: Derive every score from ordered numeric margins, counting ties as skipped and incorrect.
# ------------------=
def summarize(rows,margins,counts=FORM):
    scores={k:dict(correct=0,answered=0,positive_correct=0,negative_correct=0,n=0) for k in counts}
    for (k,_,label,positive),margin in zip(rows,margins,strict=True):
        if k=='handwriting':
            positive=label
        choice=pick([margin,0.])
        right=choice==1-label
        scores[k]['correct']+=right
        scores[k]['answered']+=choice!=-1
        scores[k]['positive_correct' if positive else 'negative_correct']+=right
        scores[k]['n']+=1
    return scores

# ------------------------=
# FUNC: locked_forms
# DESC: Require the preregistered inputs and keys, including order and source identity.
# ------------------=
def locked_forms():
    result=forms()
    if digest(LOCK)!=PROTOCOL_SHA or manifest(result)!=read(LOCK):
        raise ValueError('changed depth panel')
    return result

# ------------------------=
# FUNC: extend
# DESC: Pair the same native, lexical, assisted and Hermes decisions with each legacy form.
# ------------------=
def extend(base,candidate,suite=None):
    from augmented import assist
    suite=suite or sys.modules[__name__]
    sheets=suite.locked_forms()
    prompts=[q for sheet in sheets for _,q,_,_ in sheet]
    arms={'Hermes':suite.reference()}
    support=lexical(prompts)
    for name,bank in [('before',base),('after',candidate)]:
        meta=read(bank/'core.json')
        neural=probe([BIN/'assess',run_file(bank),bank/'core.bin',meta['sha256']],'binary',prompts,1)
        assisted=[x or y for x,y in zip(support,neural,strict=True)]
        values,_,_=assist(prompts,assisted,[])
        for mode,v in zip(MODES,[neural,assisted,values]):
            arms[name+'_'+mode]=v
    trials=[]
    for i,rows in enumerate(sheets):
        margins={key:v[i*len(rows):(i+1)*len(rows)] for key,v in arms.items()}
        trials.append(dict(form=seal(rows),margins=margins,scores={k:summarize(rows,v,suite.FORM) for k,v in margins.items()}))
    return dict(protocol=suite.PROTOCOL_SHA,hermes=MODEL_SHA,reference=suite.HERMES,forms=trials)

# ------------------------=
# FUNC: combined
# DESC: Preserve each old and new domain separately and require a four-answer gain on every form.
# ------------------=
def combined(legacy,trial,counts=FORM):
    import copy
    result=copy.deepcopy(legacy)
    for mode in MODES:
        before,after=[trial['scores'][k+'_'+mode] for k in ('before','after')]
        for group in counts:
            result['changes'][mode][group]=after[group]['correct']-before[group]['correct']
            for metric in ('correct','answered'):
                a,b=before[group][metric],after[group][metric]
                if b<a:
                    result['regressions'].append([mode,group+'_'+metric,a,b])
    result['passed']=not result['regressions'] and legacy['passed']
    result['improved']=result['passed'] and any(v>=4 for k,v in result['changes']['unassisted'].items() if k!='coding')
    return result

# ------------------------=
# FUNC: validate_depth
# DESC: Reject substituted forms, invented counts, missing modes and masked legacy regressions.
# ------------------=
def validate_depth(report):
    from reason_gate import paired, challenge, generate, OUT
    from form import locked
    import tempfile
    suites={'depth':sys.modules[__name__]}
    if 'induction' in report:
        import induction
        suites['induction']=induction
    if 'geometry' in report:
        import geometry_transfer
        suites['geometry']=geometry_transfer
    if 'composition' in report:
        import reason_transfer
        suites['composition']=reason_transfer
    if 'concepts' in report:
        import concept_transfer
        suites['concepts']=concept_transfer
    if 'fluid_transfer' in report:
        import fluid_transfer
        suites['fluid_transfer']=fluid_transfer
    if 'structure_transfer' in report:
        import structure_transfer
        suites['structure_transfer']=structure_transfer
    if 'path_transfer' in report:
        import path_transfer
        suites['path_transfer']=path_transfer
    panels=[]
    for name,suite in suites.items():
        depth=report[name]
        if (depth['protocol']!=suite.PROTOCOL_SHA or depth['hermes']!=MODEL_SHA or depth['reference']!=suite.HERMES
                or [v for trial in depth['forms'] for v in trial['margins']['Hermes']]!=suite.reference()):
            raise ValueError('wrong extension')
        panels.append((suite.FORM,list(zip(suite.locked_forms(),depth['forms'],strict=True))))
    with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
        d=Path(path)
        legacy=[locked(d/'a'),generate(d,read(OUT/'replication.json')['seed']),
                challenge(d,15800028201764375040),challenge(d,report['seed'])]
        for i,(old,row) in enumerate(zip(legacy,report['forms'],strict=True)):
            result=paired(old,row['before'],row['after'])
            for counts,items in panels:
                rows,trial=items[i]
                if trial['form']!=seal(rows) or row['form']!=seal(old):
                    raise ValueError('unpaired form')
                for key in ['Hermes']+[arm+'_'+m for arm in ['before','after'] for m in MODES]:
                    if summarize(rows,trial['margins'][key],counts)!=trial['scores'][key]:
                        raise ValueError('changed decisions')
                result=combined(result,trial,counts)
            if result!=row['gate']:
                raise ValueError('changed assessment')
