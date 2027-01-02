"""Paired semantic transfer on SimVerb-3500 (Gerz et al., 2016, CC BY 4.0).
Source https://www.repository.cam.ac.uk/items/8a568201-0fa4-4e54-81b1-f920102492ea
"""
from archive_paths import run_file
import csv
import json
import os
import random
import sys
import time
from zipfile import ZipFile

from standard import ROOT, BIN, SUFFIX, digest, read, seal, probe
from depth import MODEL_SHA, SOURCE, SHA
from induction import REVERSE
from human_hermes import fingerprint, measure
from versions import paths

ARCHIVE = SOURCE.with_name('simverb.zip')
SOURCE_SHA = 'dcd3d5a43724d4e763b9c7f7f28f3785c5cc73e79144346c3b5904c667719530'
LOCK = ROOT/'bench/results/simverb-v1.json'
SEED = 76139852
PARENT = read(ROOT/'artifacts/versions.json')['versions']['0.11.0']
TEMPLATES = ('Are {} and {} similar in meaning?', 'Is {} close in meaning to {}?',
             'Do {} and {} have similar meanings?', 'Could {} and {} have similar meanings?')

# ------------------------=
# FUNC: pairs
# DESC: Remove reversed duplicates, SimLex contamination and middling ratings before sampling.
# ------------------=
def pairs(split):
    if digest(ARCHIVE) != SOURCE_SHA or digest(SOURCE) != SHA:
        raise ValueError('dataset drift')
    with SOURCE.open() as f:
        seen = {tuple(sorted((r['word1'],r['word2']))) for r in csv.DictReader(f,delimiter='\t')}
    result = []
    with ZipFile(ARCHIVE) as z:
        for line in z.read('data/SimVerb-'+split+'.txt').decode().splitlines():
            a,b,_,score,*_ = line.split()
            key = tuple(sorted((a,b)))
            if key not in seen and (float(score)<=3 or float(score)>=7):
                result.append((a,b,int(float(score)>=7)))
            seen.add(key)
    return result

# ------------------------=
# FUNC: trial
# DESC: Balance wording and option positions within each class. Never send labels to inference.
# ------------------=
def trial():
    dev = pairs('500-dev')
    exclude = {tuple(sorted((a,b))) for a,b,_ in dev}
    test = pairs('3000-test')
    rows = []
    rng = random.Random(SEED)
    for y in (0,1):
        pool = [(a,b) for a,b,t in test if t==y and tuple(sorted((a,b))) not in exclude]
        for i,(a,b) in enumerate(rng.sample(pool,384)):
            if rng.getrandbits(1):
                a,b = b,a
            swap = i%2
            q = TEMPLATES[(i//2)%4].format(a,b)+(REVERSE if swap else SUFFIX)
            rows.append((q,y^swap))
    rng.shuffle(rows)
    prompts = [q for q,_ in rows]
    spec = dict(source=SOURCE_SHA,excluded=SHA,dev=seal(dev),training_count=len(dev),
                seed=SEED,keys=seal(rows),prompts=fingerprint(prompts),count=len(rows),
                model=PARENT['model'],bank=PARENT['bank'],hermes=MODEL_SHA,
                metric='Correct first choices, ties count as misses. Two-sided exact paired test vs parent.')
    return rows,spec

# ------------------------=
# FUNC: baseline
# DESC: Run both pinned CPU checkpoints on identical inputs and retain anonymous scores.
# ------------------=
def baseline(prompts,folder):
    from hermes_matrix import MODEL
    bank,model = paths(PARENT)
    if (digest(run_file(model))!=PARENT['model'] or digest(bank/'core.bin')!=PARENT['bank']
            or digest(ROOT.parent/MODEL)!=MODEL_SHA):
        raise ValueError('checkpoint mismatch')
    start = time.monotonic()
    margins = probe([BIN/'assess',run_file(model),bank/'core.bin',PARENT['bank']],'binary',prompts,1)
    data = dict(sha256=fingerprint(prompts),seconds=time.monotonic()-start,margins=margins)
    (folder/'ariaes.json').write_text(json.dumps(data,allow_nan=False)+'\n')
    measure(prompts,folder)

if __name__=='__main__':
    rows,spec = trial()
    if sys.argv[1:]==['lock']:
        with LOCK.open('x') as f:
            json.dump(spec,f,indent=2)
            f.write('\n')
    elif sys.argv[1:]==['reference'] and read(LOCK)==spec:
        folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        folder.mkdir()
        print(folder,flush=True)
        baseline([q for q,_ in rows],folder)
    else:
        raise ValueError('use lock or reference on the original protocol')
