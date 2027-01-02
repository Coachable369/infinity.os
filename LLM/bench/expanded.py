"""Record choice IDs, abstentions, resource statistics, and open-answer controls."""
from collections import Counter
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
from battery import FACULTIES, generate, prompt
from chat import ROOT, run
from faculties import evaluate

CACHE = ROOT.parent/'build/ariaes'
OUT = ROOT/'bench/results/relations'


# ------------------------=
# FUNC: summarize
# DESC: Include every question in the denominator and report the chance level separately.
# ------------------=
def summarize(rows):
    scores = {}
    for group in FACULTIES + ['overall']:
        sample = [r for r in rows if group=='overall' or r['group']==group]
        engines = {}
        for mode in ('horizon-core','horizon-core-stem','relations-core','hermes'):
            if mode not in sample[0]:
                continue
            hits = sum(r[mode]==r['key'] for r in sample)
            declines = sum(r[mode] is None for r in sample)
            engines[mode] = dict(correct=hits, total=len(sample), abstained=declines,
                                 accuracy=round(100*hits/len(sample),2))
        reference = engines['hermes']['correct']
        for v in engines.values():
            v['hermes_index'] = round(100*v['correct']/reference,1) if reference else None
        scores[group] = engines
    return scores


# ------------------------=
# FUNC: collect
# DESC: Run Ariaes from clean state, then map the returned answer to a candidate without guessing.
# ------------------=
def collect(items,mode,stem=False):
    inputs = [[[r['question'] if stem else prompt(r)]] for r in items]
    result = run(mode,inputs,quiet=True)
    if stem:
        mode += '-stem'
    for r,reply in zip(items,result['rows'],strict=True):
        options = [s.casefold() for s in r['choices']]
        text = reply['reply'].strip().casefold()
        r[mode] = None
        if reply['complete']:
            if text in options:
                r[mode] = options.index(text)
            elif not stem and text in ('a','b','c','d'):
                r[mode] = ord(text)-ord('a')
        r[mode+'_answer'] = text
        r[mode+'_source'] = reply['source']
    return dict(peak_bytes=result['peak_bytes'],load_ms=result['load_ms'],
                median_ms=statistics.median(r['ms'] for r in result['rows']),
                routes=Counter(r['source'] for r in result['rows']))


# ------------------------=
# FUNC: validate
# DESC: Detect duplicate trials, broken answer positions, or mismatched Hermes score records.
# ------------------=
def validate(items, scores, text):
    if ''.join(prompt(r)+'\n' for r in items)!=text or len(scores)!=len(items):
        raise ValueError('question set changed')
    if len({prompt(r) for r in items})!=1600:
        raise ValueError('duplicate trial')
    for group in FACULTIES:
        part = [r for r in items if r['group']==group]
        for key in ['key','family']:
            if Counter(r[key] for r in part)!=Counter({i:50 for i in range(4)}):
                raise ValueError('unbalanced trials')
    for row,logits in zip(items,scores,strict=True):
        if len(set(row['choices']))!=4 or len(logits)!=4 or not all(map(math.isfinite,logits)):
            raise ValueError('invalid row')
        row['hermes_logits']=logits
        row['hermes']=max(range(4),key=logits.__getitem__)


# ------------------------=
# FUNC: main
# DESC: Emit a reproducible comparison alongside the original open-ended conversation control.
# ------------------=
def main(argv=None):
    p = argparse.ArgumentParser()
    p.add_argument('--recorded',action='store_true')
    p.add_argument('--live',action='store_true')
    args=p.parse_args(argv)
    if args.recorded and args.live:
        p.error('choose a single Hermes source')
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    print(folder,flush=True)
    items=generate()
    if args.recorded:
        prior=json.loads((OUT/'trials.json').read_text())
        text=''.join(prompt(r)+'\n' for r in prior)
        scores=[r['hermes_logits'] for r in prior]
    elif args.live:
        from hermes_matrix import forward
        text=''.join(prompt(r)+'\n' for r in items)
        scores=forward(text.splitlines())
    else:
        text=(CACHE/'questions.txt').read_text()
        scores=json.loads((CACHE/'hermes.json').read_text())
    validate(items,scores,text)
    report=dict(build=folder.name,questions_sha256=hashlib.sha256(text.encode()).hexdigest(),chance=25,
                ariaes={mode:collect(items,mode) for mode in ['horizon-core','relations-core']})
    report['ariaes']['horizon-core-stem']=collect(items,'horizon-core',True)
    report['scores']=summarize(items)
    for group,engines in report['scores'].items():
        print(group,[s['correct'] for s in engines.values()],flush=True)
    (folder/'metrics.json').write_text(json.dumps(report,indent=2)+'\n')
    (folder/'trials.json').write_text(json.dumps(items,indent=2)+'\n')
    evaluate(folder,['relations-core'])


if __name__=='__main__':
    main()
