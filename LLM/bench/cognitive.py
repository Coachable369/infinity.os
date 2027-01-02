"""Isolated A/B trials and open generation. No training step reads this module."""
from collections import Counter
from math import isfinite
import csv
import json
import os
from pathlib import Path
import random
import statistics
import struct
import subprocess
import sys

from chat import ROOT, BIN, run
from human import REFERENCE, TARGET, decide, score, rank
from human_data import archive, load_study, load_vocabulary
from human_hermes import fingerprint, measure
from quality import groups, challenge, vocabulary

sys.path.insert(0,str(ROOT))
from cognition import CHAINS, corpus, digest, words

SUFFIX = ' A) Yes B) No. Answer A or B.'
OUT = Path(__file__).parent/'results/cognition'

# ------------------------=
# FUNC: cases
# DESC: Balance binary answers within each family and hold out whole phrasings and compositions.
# ------------------=
def cases():
    rng = random.Random(77275)
    for i,(a,_,c) in enumerate(CHAINS):
        other = CHAINS[(i+17)%len(CHAINS)][-1]
        for word in [c,other]:
            yield 'word_bridge',f'Do {a} and {word} mean the same thing?',word==c
    for cycle in ['north east south west'.split(),'up right down left'.split()]:
        for i,d in enumerate(cycle):
            for shift,turn in [(1,'right'),(-1,'left'),(2,'around'),(0,'straight')]:
                correct = cycle[(i+shift)%4]
                for pos in [correct,rng.choice([v for v in cycle if v!=correct])]:
                    yield 'single_turn',f'I am facing {d}. I turn {turn}. Am I now facing {pos}?',pos==correct
            for first,x in [('right',1),('left',-1)]:
                for second,y in [('right',1),('left',-1)]:
                    correct = cycle[(i+x+y)%4]
                    for pos in [correct,rng.choice([v for v in cycle if v!=correct])]:
                        yield 'double_turn',f'Face {d}. Turn {first} then turn {second}. Do I face {pos}?',pos==correct
    for n in range(32):
        items = rng.sample(list('abcdefghijklmnopqrstuvwxyz'),8+n%5)
        outside = rng.choice([x for x in 'abcdefghijklmnopqrstuvwxyz' if x not in items])
        for value in [rng.choice(items),outside]:
            yield 'longer_list',f'Is {value} in this sequence of letters? {" ".join(items)}',value in items
        items = rng.sample('key coin star box bus ring moon hat ball pen plate lamp cup'.split(),5)
        pos = n%2
        for value in [items[-pos],rng.choice(items[1:-1])]:
            yield 'new_objects',f'Is {value} {["first","last"][pos]} in {" ".join(items)}?',value==items[-pos]

# ------------------------=
# FUNC: fresh
# DESC: Reserve new surface forms, unseen first-to-last bindings and three-turn compositions.
# ------------------=
def fresh():
    rng = random.Random(183719)
    for i,(a,_,c) in enumerate(CHAINS):
        for word in [a,CHAINS[(i+13)%len(CHAINS)][0]]:
            yield 'reverse_words',f'Is {c} a word with a similar meaning to {word}?',word==a
    compass = 'north east south west'.split()
    for i,d in enumerate(compass):
        for j in range(8):
            moves = [('left' if j & (1<<k) else 'right') for k in range(3)]
            dest = compass[(i+3-2*j.bit_count())%4]
            for pos in [dest,rng.choice([v for v in compass if v!=dest])]:
                yield 'three_turns',f'We start facing {d}. Turn {" then turn ".join(moves)}. Do we face {pos}?',pos==dest
    for i,d in enumerate(compass):
        for shift,turn in [(1,'right'),(-1,'left'),(2,'around'),(0,'straight')]:
            dest = compass[(i+shift)%4]
            for pos in [dest,rng.choice([v for v in compass if v!=dest])]:
                yield 'new_turn',f'If we face {d} and turn {turn} do we now face {pos}?',pos==dest
    for n in range(32):
        seq = rng.sample(list('abcdefghijklmnopqrstuvwxyz'),16+n%4)
        absent = rng.choice([x for x in 'abcdefghijklmnopqrstuvwxyz' if x not in seq])
        for value in [rng.choice(seq),absent]:
            yield 'extrapolate',f'Is {value} one of these items {" ".join(seq)}?',value in seq
        seq = rng.sample('film river ice eye gift food light arrow plate sky wall bag night ring water coin'.split(),6)
        pos = -(n%2)
        for value in [seq[pos],rng.choice(seq[1:-1])]:
            yield 'new_names',f'Is {value} the {["first","last"][pos]} in this list {" ".join(seq)}?',value==seq[pos]

# ------------------------=
# FUNC: generate
# DESC: Score completed single-token generations in the native decoder, retaining every abstention.
# ------------------=
def generate(mode,items):
    ids = vocabulary(mode)
    record = run(mode,[[[q]] for _,q,_ in items],quiet=True)
    result = {}
    for (group,_,target),row in zip(items,record['rows'],strict=True):
        if row['source'] not in ('neural','declined'):
            raise ValueError('assisted route')
        entry = result.setdefault(group,Counter())
        entry['n'] += 1
        entry['completed'] += int(row['complete'])
        entry['expert_calls'] += row['expert_calls']
        entry['correct'] += int(row['complete'] and row['class_id']==ids.get(target,-1))
    return dict(groups=result,peak_bytes=record['peak_bytes'],load_ms=record['load_ms'],
                median_ms=statistics.median(row['ms'] for row in record['rows']),
                classes=[row['class_id'] if row['complete'] else None for row in record['rows']])

# ------------------------=
# FUNC: margins
# DESC: Read A minus B logits from the native model before free-generation rejection. Unsupported inputs abstain.
# ------------------=
def margins(mode,prompts):
    raw = subprocess.check_output([BIN/'ariaes','--frames',mode+'-ab'],input=('\n'.join(prompts)+'\n').encode())
    if len(raw)!=4*len(prompts):
        raise ValueError('trial count')
    return list(struct.unpack(f'<{len(prompts)}f',raw))

# ------------------------=
# FUNC: compare
# DESC: Keep coverage, both answer classes and precision on complete contrasting pairs visible.
# ------------------=
def compare(trials,values):
    result = {}
    both = False
    for i,((g,_,key),v) in enumerate(zip(trials,values,strict=True)):
        if not isfinite(v):
            raise ValueError("non-finite decision")
        m = result.setdefault(g,Counter())
        correct = v!=0 and (v>0)==key
        m['n'] += 1
        m['answered'] += int(v!=0)
        m['yes'] += int(v>0)
        m['correct'] += int(correct)
        if i%2:
            assert trials[i-1][0]==g and trials[i-1][2]!=key
            m['pairs_correct'] += int(both and correct)
        both = correct
    return result

# ------------------------=
# FUNC: clean_cohorts
# DESC: Remove whole items affected by prompt overlap and recompute each respondent's paired subtotal.
# ------------------=
def clean_cohorts(tasks,keep):
    hist = {s:Counter() for s in ['V','R','M','total','without_memory','pairs']}
    fields = [f'{s}Q{i}s' for s,n in [('V',7),('R',6),('M',6)] for i in range(1,n+1)]
    with archive('FSIQ_0.1_data.zip',False) as z:
        rows = csv.DictReader(z.read('FSIQ_0.1_data/data.csv').decode().splitlines())
        for row in rows:
            scores = Counter()
            for i,field in enumerate(fields):
                if i in keep:
                    scores[tasks[i].section] += int(row[field])
            for section in 'VRM':
                hist[section][scores[section]] += 1
            hist['total'][sum(scores.values())] += 1
            hist['without_memory'][scores['V']+scores['R']] += 1
    with archive('VIQT_data.zip',False) as z:
        import re
        lines = z.read('VIQT_data/codebook.txt').decode().splitlines()
        keys = [line.split()[:2] for line in lines if re.match(r'^Q\d+\s',line)]
        rows = csv.DictReader(z.read('VIQT_data/VIQT_data.csv').decode('latin1').splitlines(),delimiter='\t')
        for row in rows:
            subtotal = sum(100 if int(row[name])==int(key) else 0 if row[name]=='-1' else -35
                           for i,(name,key) in enumerate(keys,len(fields)) if i in keep)
            hist['pairs'][subtotal] += 1
    if any(sum(h.values())!=(12173 if k=='pairs' else 3194) for k,h in hist.items()):
        raise ValueError('incomplete cohort')
    return hist

# ------------------------=
# FUNC: study
# DESC: Use the existing locked human comparison and checksum-matched archived Hermes reference.
# ------------------=
def study(used):
    tasks,_ = load_study()
    pairs,_ = load_vocabulary()
    tasks += pairs
    prompts = [p for task in tasks for p in task.prompts]
    overlap = sum(tuple(words(p,True)) in used for p in prompts)
    keep = {i for i,t in enumerate(tasks) if all(tuple(words(p,True)) not in used for p in t.prompts)}
    clean = [t for i,t in enumerate(tasks) if i in keep]
    norms = clean_cohorts(tasks,keep)
    ref = json.loads(REFERENCE.read_bytes())
    if fingerprint(prompts)!=ref['sha256']:
        raise ValueError('human reference drift')
    report = dict(target=TARGET,overlap=overlap,excluded_indices=sorted(set(range(len(tasks)))-keep),prompts_sha256=ref['sha256'],hermes_build=ref['build'],
                  ceiling=rank(norms['total'],max(norms['total']),sum(t.maximum for t in clean if t.section!='pairs')),
                  scores={},decisions={},human_clinical_iq=None)
    for mode in ['cognitive','cognitive-dense','hermes']:
        values = [a-b for a,b in ref['logits']] if mode=='hermes' else margins(mode,prompts)
        offset = 0
        decisions = []
        covered = Counter()
        for i,t in enumerate(tasks):
            n = len(t.prompts)
            support = values[offset:offset+n]
            offset += n
            if i not in keep:
                continue
            decisions.append(decide(t.section,support))
            covered[t.section] += sum(v!=0 for v in support)
        assert offset==len(values)
        scores = score(clean,norms,decisions)
        report['scores'][mode] = dict(scores,coverage=covered,target_met=(
            scores['total']['lower_bound_reaches_target'] and not scores['total']['outside_observed_range']
            and not any(scores[k]['constant_response'] for k in 'VRM')))
        report['decisions'][mode] = decisions
    return report

# ------------------------=
# FUNC: benchmark
# DESC: Audit train overlap, run frozen trial orders and retain anonymous outcomes for replay.
# ------------------=
def benchmark(live,extra=False):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    _,_,_,data,_,cal = corpus()
    used = {tuple(words(q,True)) for rows in [*data.values(),cal] for _,_,q in rows}
    trials = [(g,q+SUFFIX,key) for g,q,key in (fresh() if extra else cases())]
    prompts = [q for _,q,_ in trials]
    keys = {tuple(words(p,True)) for p in prompts}
    if len(keys)!=len(prompts) or keys & used:
        raise ValueError('duplicate or seen prompt')
    if extra and keys & {tuple(words(q+SUFFIX,True)) for _,q,_ in cases()}:
        raise ValueError('prior challenge overlap')
    if live:
        ref = measure(prompts,folder)
    else:
        ref = json.loads((OUT/('fresh' if extra else 'first')/'hermes.json').read_bytes())
    if ref['sha256']!=fingerprint(prompts):
        raise ValueError('changed trial order')
    if os.environ.get('ARIAES_GENERAL_SHA256'):
        raise ValueError('benchmark requires the pinned baseline')
    report = dict(build=folder.name,hermes_build=ref['build'],n=len(prompts),sha256=ref['sha256'],
                  backbone=digest(ROOT/'artifacts/cognition/ariaes.bin'),
                  bank=(ROOT/'artifacts/cognition/core.sha256').read_text().strip(),
                  binary={},generation={},margins={})
    items = [(g,q,'A' if key else 'B') for g,q,key in trials]
    for name,group in [*groups(),*challenge()]:
        if name in ('ordering','location','revision'):
            items.extend((name,p,key) for p,key in group)
    for d,answer in zip(['north','east','south','west'],['east','south','west','north']):
        for prefix in ('i am facing','my arrow points','i start facing','we face'):
            items.append(('open_turn',f'{prefix} {d} and turn right which direction now',answer))
    items.extend(('open_word',f'give one word similar to {a}',b) for a,b,_ in CHAINS)
    if extra:
        for i,d in enumerate(['north','east','south','west']):
            for t,n in [('left',-1),('right',1),('around',2),('straight',0)]:
                for u,m in [('left',-1),('right',1),('around',2),('straight',0)]:
                    items.append(('open_double',f'We start facing {d} turn {t} then turn {u} which way now',
                                  ['north','east','south','west'][(i+n+m)%4]))
    assert all(tuple(words(q,True)) not in used for g,q,_ in items if g.startswith('open_'))
    report['generation_sha256'] = fingerprint([q for _,q,_ in items])
    for mode in ['single-core','cognitive-dense','cognitive','hermes']:
        if mode!='hermes':
            report['generation'][mode] = generate(mode,items)
        if mode!='single-core':
            values = [a-b for a,b in ref['logits']] if mode=='hermes' else margins(mode,prompts)
            report['margins'][mode] = values
            report['binary'][mode] = compare(trials,values)
            print(mode,report['binary'][mode])
    (folder/'metrics.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    human = study(used)
    (folder/'human.json').write_text(json.dumps(human,indent=2,allow_nan=False)+'\n')
    print(folder,[(k,v['total']['norm_score']) for k,v in human['scores'].items()])

if __name__=='__main__':
    benchmark('--live' in sys.argv,'--fresh' in sys.argv)
