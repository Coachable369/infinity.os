"""Seal passage reading and independent quantitative transfer without candidate outputs."""
from collections import Counter
import json
import re
import random

from qa14_base import ROOT,output,read,save,digest,require

DATA=ROOT.parent/'build/ariaes/r30'
PINS={'train-v1.1.json':'3527663986b8295af4f7fcdff1ba1ff3f72d07d61a20f487cb238a6ef92fd955',
      'dev-v1.1.json':'95aa6a52d5d6a735563366753ca50492a658031da74f301ac5238b03966972c9',
      'gsm-train.jsonl':'17f347dc51477c50d4efb83959dbb7c56297aba886e5544ee2aaed3024813465',
      'SVAMP.json':'5be77703a6d891ae476d7c082787ad361392aa02453b132516cdd5f4e7934e3e'}


# ------------------------=
# FUNC: normalized
# DESC: Remove case and number changes when detecting repeated questions.
# ------------------=
def normalized(s):
    return ' '.join(re.findall(r'[a-z]+|#',re.sub(r'\d+','#',s.lower())))


# ------------------------=
# FUNC: consensus
# DESC: Keep a majority span and require a single literal occurrence later.
# ------------------=
def consensus(qa):
    counts=Counter(a['text'] for a in qa['answers'])
    a,n=counts.most_common(1)[0]
    if n>len(qa['answers'])/2 and 0<len(a)<=50:
        return a


# ------------------------=
# FUNC: passages
# DESC: Draw independent questions with a competing fact of the same article in view.
# ------------------=
def passages(rng,excluded_bodies=(),excluded_questions=(),max_length=535):
    train=read(DATA/'train-v1.1.json')['data']
    titles={t['title'] for t in train}
    seen={normalized(q['question']) for t in train for p in t['paragraphs'] for q in p['qas']}
    seen.update(excluded_questions)
    used=set()
    counts=Counter()
    paragraphs=[(t['title'],p) for t in read(DATA/'dev-v1.1.json')['data'] if t['title'] not in titles
                for p in t['paragraphs']]
    rng.shuffle(paragraphs)
    for title,p in paragraphs:
        body=' '.join(p['context'].split())
        if (len(body)>max_length or not body.isascii() or body in used or counts[title]>=4
                or normalized(body) in excluded_bodies):
            continue
        choices=[]
        for q in p['qas']:
            text=' '.join(q['question'].split())
            a=consensus(q)
            if a and text.isascii() and normalized(text) not in seen and body.lower().count(a.lower())==1:
                choices.append((text,a))
        pairs=[(q,a,b) for q,a in choices for r,b in choices if q!=r and a.lower() not in b.lower()
               and b.lower() not in a.lower() and a.lower() not in q.lower() and b.lower() not in q.lower()]
        if pairs:
            q,a,b=rng.choice(pairs)
            seen.add(normalized(q))
            used.add(body)
            counts[title]+=1
            yield title,'Passage: '+body+' Question: '+q,a,b


# ------------------------=
# FUNC: arithmetic
# DESC: Sample unseen problem texts, with plausible competing values generated without equations.
# ------------------=
def arithmetic(rng):
    with (DATA/'gsm-train.jsonl').open() as f:
        seen={normalized(json.loads(line)['question']) for line in f}
    rows=read(DATA/'SVAMP.json')
    rng.shuffle(rows)
    for item in rows:
        body=' '.join(item['Body'].split())
        q=' '.join(item['Question'].split())
        s=body+' '+q
        key=normalized(s)
        if not s.isascii() or key in seen or len(s)>475 or re.search(r'\d[.,]\d',s):
            continue
        values=[int(v) for v in re.findall(r'\b\d+\b',s)]
        y=item['Answer']
        if not 2<=len(values)<=5 or not 0<y<=100000 or y!=int(y):
            continue
        pool=set()
        for i,a in enumerate(values):
            for j,b in enumerate(values):
                if i!=j:
                    pool.update([a+b,a-b,a*b])
                    if b and not a%b:
                        pool.add(a//b)
        pool=sorted(v for v in pool if 0<v<=100000 and v!=y)
        if pool:
            seen.add(key)
            yield normalized(body),s,str(int(y)),str(rng.choice(pool))


# ------------------------=
# FUNC: freeze
# DESC: Shuffle orders independently with respondent prompts separated from key material.
# ------------------=
def freeze(out):
    for name,pin in PINS.items():
        require(digest(DATA/name)==pin)
    rng=random.Random(370213)
    pairs=[]
    for tag,source in [('reading',passages),('math',arithmetic)]:
        groups=set()
        for i,(group,s,a,b) in enumerate(source(rng)):
            groups.add(group)
            for side,(x,y) in enumerate([(a,b),(b,a)]):
                prompt=f'{s} A) {x} B) {y} Answer A or B.'
                require(prompt.isascii() and prompt.isprintable() and len(prompt)<900)
                pairs.append(([prompt,0],[tag,group,i,side]))
            if i==95:
                break
        print(tag,len(groups))
    require(len(pairs)==384 and len({p[0] for p,k in pairs})==384)
    rng.shuffle(pairs)
    save(out,'inputs',[p for p,k in pairs])
    save(out,'keys',[k for p,k in pairs])
    lock={k:digest(out/(k+'.json')) for k in ['inputs','keys']}
    save(out,'lock',lock)
    print(lock,digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
