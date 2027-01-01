"""Offline overlap triage. No pretrained models. All matches remain in the denominator."""
import json
import re
from pathlib import Path
from collections import Counter
import argparse
import math

# ------------------------=
# FUNC: normalize
# DESC: Canonicalize stems independently of the order and content of the answers.
# ------------------=
def normalize(s,mask=False):
    stem=re.sub(r'^Unrelated tag \d+\. ','',s.split(' A) ')[0])
    if mask:
        stem=re.sub(r'\b[BDFGHJKLMNPRSTVWZ][aeiou](?:[bdfghjklmnprstvwz][aeiou]){2}\b',' entity ',stem)
        stem=re.sub(r'\d+',' number ',stem)
    return ' '.join(re.findall(r'\w+',stem.casefold()))

# ------------------------=
# FUNC: sketch
# DESC: Use weighted unigram and adjacent-pair features to flag closely related templates.
# ------------------=
def sketch(s):
    w=normalize(s,True).split()
    return set(w)|set(zip(w,w[1:]))

# ------------------------=
# FUNC: compare
# DESC: Screen against reference prompts with exact, masked and cosine measures.
# ------------------=
def compare(rows,reference):
    left=[sketch(x) for x in rows]
    right=[sketch(x) for x in reference]
    freq=Counter(k for s in left+right for k in s)
    weights={k:(1+math.log((1+len(left)+len(right))/(1+v)))**2 for k,v in freq.items()}
    reverse={}
    for j,s in enumerate(right):
        for k in s:
            reverse.setdefault(k,[]).append(j)
    norm=[math.sqrt(sum(weights[k] for k in s)) for s in right]
    matched=[]
    for i,s in enumerate(left):
        t=Counter()
        for k in sorted(s,key=str):
            w=weights[k]
            for j in reverse.get(k,()):
                t[j]+=w
        length=math.sqrt(sum(weights[k] for k in s))
        best=max(((v/(length*norm[j]),j) for j,v in t.items()),default=(0.,-1))
        if best[0]>=.85:
            matched.append([i,best[1],round(best[0],6)])
    exact={normalize(x) for x in reference}
    masked={normalize(x,True) for x in reference}
    return dict(n=len(rows),references=len(reference),exact=sum(normalize(x) in exact for x in rows),
                masked=sum(normalize(x,True) in masked for x in rows),near=matched)

# ------------------------=
# FUNC: inspect
# DESC: Report repetition separately within the generator and against the external material.
# ------------------=
def inspect(form,refs):
    prompts=json.loads((form/'inputs.json').read_text())
    truth=json.loads((form/'keys.json').read_text())
    main=[p[0] for p,t in zip(prompts,truth,strict=True) if t['split']=='final']
    refs=dict(refs,development=[p[0] for p,t in zip(prompts,truth,strict=True) if t['split'] in ('validation','dev')])
    return dict(unique_stems=len({normalize(q) for q in main}),templates=len({normalize(q,True) for q in main}),
                comparisons={k:compare(main,v) for k,v in refs.items()})

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('form',type=Path)
    parser.add_argument('reference',type=Path,help='JSON object mapping corpus names to arrays of prompts')
    args=parser.parse_args()
    print(json.dumps(inspect(args.form,json.loads(args.reference.read_text())),indent=2))
