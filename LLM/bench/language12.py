"""Matched sentence inference and cause/effect comparisons, CPU only."""
import json
import os
import random
import re
import sys

import pyarrow.parquet as pq

from cross_domain import PIQA_SHA, SEED as OLD_SEED
from human_hermes import fingerprint
from simverb import PARENT, MODEL_SHA, baseline
from standard import ROOT, digest, seal
from transfer12 import COPA, COPA_SHA, causal

SEED = 407123
FILES = {
    'ecare-train': '4e0fdab5318f7cee8a09b0c88741ff338f7df8ef905c6859fda3264e56a34b17',
    'ecare-validation': '5dd74abce0ed444a5eb7e16762fe54c599d45b4a3ae3a5a75f0d57acc37e2239',
    'snli-train': 'ef9a7b25d97390a62aeda7abe26aec8640600f50b818eaeb9107097d60ac6620',
    'snli-validation': '00f5ed8deaed007fef3022f0215b287efbab815b1bb31ac3f3ff4f4129d41ffe',
    'rte': 'b3740aac80522a9a86e9d926287b813531eeabdead967399b1fd899c640fac76',
    'piqa': PIQA_SHA, 'copa': COPA_SHA,
}

# ------------------------=
# FUNC: table
# DESC: Reject changed input bytes and read only fields needed for comparative inference.
# ------------------=
def table(name):
    path = COPA.with_name(name + '.parquet')
    if digest(path) != FILES[name]:
        raise ValueError('dataset drift')
    return pq.read_table(path)

# ------------------------=
# FUNC: normalized
# DESC: Match premises despite punctuation, spaces and case.
# ------------------=
def normalized(text):
    return ' '.join(re.findall(r'\w+', text.casefold()))

# ------------------------=
# FUNC: trials
# DESC: Freeze distinct stimuli, class proportions and counterbalanced answer order before inference.
# ------------------=
def trials():
    rng = random.Random(SEED)
    rows = []
    for name in ('ecare-validation', 'snli-validation', 'rte', 'piqa'):
        items = table(name).to_pylist()
        blocked = set()
        if name == 'piqa':
            blocked = {normalized(t['goal']) for t in random.Random(OLD_SEED).sample(items, 192)}
        rng.shuffle(items)
        counts = [0, 0, 0]
        for r in items:
            premise = r.get('premise', r.get('goal'))
            label = int(r['label'])
            if label < 0 or normalized(premise) in blocked:
                continue
            if name == 'snli-validation' and counts[label] >= (96, 48, 48)[label]:
                continue
            if name in ('rte', 'snli-validation'):
                reverse = counts[label] % 2
                options = 'No B) Yes' if reverse else 'Yes B) No'
                q = f"Premise: {premise} Hypothesis: {r['hypothesis']} Does the premise entail the hypothesis? A) {options}. Answer A or B."
                key = int(label == 0) ^ reverse
            else:
                kind = r.get('question', 'solution')
                a,b = (r['sol1'],r['sol2']) if name == 'piqa' else (r['choice1'],r['choice2'])
                q = f'{premise} Which is the more likely {kind}? A) {a} B) {b} Answer A or B.'
                key = 1-label
            q = ' '.join(q.split())
            if len(q.encode()) > 950 or not q.isascii():
                continue
            blocked.add(normalized(premise))
            rows.append((name,q,key))
            counts[label] += 1
            if sum(counts) == 192:
                break
        if sum(counts) != 192:
            raise ValueError((name,counts))
    rows.extend(causal())
    if len(set(q for _,q,_ in rows)) != len(rows):
        raise ValueError('duplicate prompts')
    return rows

# ------------------------=
# FUNC: protocol
# DESC: Bind both CPU checkpoints, all labels and the exact ordered prompts.
# ------------------=
def protocol(rows):
    return dict(seed=SEED, files=FILES, parent=PARENT['model'], bank=PARENT['bank'], hermes=MODEL_SHA,
                prompts=fingerprint([q for _,q,_ in rows]), keys=seal(rows), count=len(rows))

if __name__ == '__main__':
    if sys.argv[1:] != ['reference']:
        raise SystemExit('expected reference')
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out, flush=True)
    rows = trials()
    (out/'lock.json').write_text(json.dumps(protocol(rows),indent=2)+'\n')
    baseline([q for _,q,_ in rows],out)
