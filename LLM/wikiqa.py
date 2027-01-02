"""Pinned WikiQA research data. Neither query labels nor test rows enter document retrieval."""
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import random
import re
import sys
import urllib.request

ROOT = Path(__file__).resolve().parent
CACHE = ROOT.parent/'build/ariaes/wikiqa'
REV = '3f104672b5de699878fe7907afc486f0de325eb5'
HASHES = dict(train='55e3c86de5f7922f68320e8a7f527a854e6add14f9e5f72b9cca97efcdc915ea',
              validation='7b774df06cb641feab1e7e3d01aa80eada5443b6a6c2807233d7837c2c50bc4e',
              test='eb309da359eda13c4a68fcd0dbff5cc7fc4b73d8fda2585d162606dc035b9c48')

# ------------------------=
# FUNC: load
# DESC: Verify pinned bytes before decoding and retain original passage order and row identity.
# ------------------=
def load(split,fetch=False):
    import pyarrow.parquet as pq
    path = CACHE/(split+'.parquet')
    if fetch and not path.exists():
        CACHE.mkdir(exist_ok=True,parents=True)
        url = f'https://huggingface.co/datasets/microsoft/wiki_qa/resolve/{REV}/data/{split}-00000-of-00001.parquet'
        with urllib.request.urlopen(url,timeout=60) as r:
            data = r.read(4_000_000)
        if hashlib.sha256(data).hexdigest()!=HASHES[split]:
            raise ValueError(split)
        path.write_bytes(data)
    if hashlib.sha256(path.read_bytes()).hexdigest()!=HASHES[split]:
        raise ValueError('unverified corpus')
    groups = defaultdict(list)
    for r in pq.read_table(path).to_pylist():
        groups[r['question_id']].append((r['question'],r['answer'],int(r['label'])))
    return dict(groups)

# ------------------------=
# FUNC: subset
# DESC: Randomly select questions before looking at scores. Retain every candidate in each selected group.
# ------------------=
def subset(split,count):
    groups = load(split)
    ids = sorted(k for k,rows in groups.items() if 1<len(rows)<=12 and 0<sum(r[2] for r in rows)<len(rows))
    return {k:groups[k] for k in random.Random(86271).sample(ids,count)}

# ------------------------=
# FUNC: teacher
# DESC: Record local teacher preference logits for training or independently for the matched comparison.
# ------------------=
def teacher(split,count):
    sys.path.insert(0,str(ROOT/'bench'))
    from hermes_matrix import forward
    groups = subset(split,count)
    lines = [f'Does the sentence answer the question? A) Yes B) No. Question: {q} Sentence: {a} Answer A or B.'
             for rows in groups.values() for q,a,_ in rows]
    if any('\n' in s or len(s.encode())>1200 for s in lines):
        raise ValueError('invalid prompt')
    raw = iter(forward(lines))
    scores = {k:[v[0]-v[1] for v in (next(raw) for _ in rows)] for k,rows in groups.items()}
    record = dict(split=split,hash=HASHES[split],build=os.environ['INFINITY_BUILD_ID'],
                  prompts=hashlib.sha256(json.dumps(lines).encode()).hexdigest(),scores=scores)
    out = ROOT/'runs'/record['build']
    out.mkdir(exist_ok=True)
    (out/(split+'.json')).write_text(json.dumps(record,allow_nan=False)+'\n')
    print(out,split,len(groups),len(lines),flush=True)

if __name__=='__main__':
    if sys.argv[1:] == ['fetch']:
        for split in HASHES:
            load(split,True)
    else:
        teacher(sys.argv[1],int(sys.argv[2]))
