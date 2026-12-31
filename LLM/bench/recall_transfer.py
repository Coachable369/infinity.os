"""Regression set and unseen contrast pairs. No score here is on the human reference scale."""
import json
import os
import random
import sys

from cognitive import ROOT, OUT, SUFFIX, compare, fresh, generate, margins, words
from human_hermes import fingerprint, measure
from matched import RESULTS, lexical, panel
from recall import EXTRA, continuation

# ------------------------=
# FUNC: contrasts
# DESC: Change one list entry or one endpoint while preserving phrasing and balancing labels.
# ------------------=
def contrasts():
    rng = random.Random(89761)
    for i,(a,_,c) in enumerate(EXTRA):
        for word in [a, EXTRA[(i+11)%len(EXTRA)][0]]:
            yield 'new_synonyms',f'Is {c} a word with a similar meaning to {word}?',word==a
    for group,low,fmt in [('short',5,'Was {} in the sequence {}?'),
                          ('long',26,'Was {} in the sequence {}?'),
                          ('rephrased',9,'Can you find {} in {}?')]:
        for _ in range(32):
            abc = rng.sample('abcdefghijklmnopqrstuvwxyz0123456789',18)
            seq = rng.choices(abc[2:],k=rng.randint(low,low+6))
            pos = rng.randrange(len(seq))
            for value in abc[:2]:
                seq[pos] = value
                yield group,fmt.format(abc[0],' '.join(seq)),value==abc[0]

# ------------------------=
# FUNC: audit
# DESC: Fail before scoring on normalized overlap with training or calibration.
# ------------------=
def audit():
    _,_,_,groups,_,cal = continuation()
    used = {tuple(words(q,True)) for rows in [*groups.values(),cal] for _,_,q in rows}
    prompts = [q for t in panel()[0] for q in t.prompts]
    prompts.extend(q+SUFFIX for _,q,_ in [*fresh(),*contrasts()])
    keys = [tuple(words(q,True)) for q in prompts]
    if used.intersection(keys) or len(keys)!=len(set(keys)):
        raise ValueError(('seen or duplicated trials',len(used.intersection(keys)),len(keys)-len(set(keys))))
    return len(keys)

# ------------------------=
# FUNC: transfer
# DESC: Verify reference ordering and compare changes on both independent and previously measured probes.
# ------------------=
def transfer(live):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    report = dict(build=folder.name,checked=audit())
    for name,items,path in [('new',list(contrasts()),RESULTS/'transfer-hermes.json'),
                            ('previous',list(fresh()),OUT/'fresh/hermes.json')]:
        prompts = [q+SUFFIX for _,q,_ in items]
        ref = measure(prompts,folder) if live and name=='new' else json.loads(path.read_bytes())
        if fingerprint(prompts)!=ref['sha256']:
            raise ValueError('changed trial order')
        values = dict(hermes=[a-b for a,b in ref['logits']])
        tools = lexical(prompts)
        for mode in ('cognitive','recall'):
            values[mode] = margins(mode,prompts)
            values[mode+'_assisted'] = [s or v for s,v in zip(tools,values[mode],strict=True)]
        scores = {m:compare(items,v) for m,v in values.items()}
        generation = {}
        targets = [(g,q+SUFFIX,'A' if key else 'B') for g,q,key in items]
        for mode in ('cognitive','recall'):
            generation[mode] = generate(mode,targets)
        report[name] = dict(scores=scores,generation=generation,sha256=ref['sha256'],hermes_build=ref['build'],n=len(items))
        for m,groups in scores.items():
            print(name,m,sum(v['correct'] for v in groups.values()),len(items),
                  {k:v['correct'] for k,v in groups.items()})
    (folder/'transfer.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print(folder)

if __name__=='__main__':
    transfer('--live' in sys.argv)
