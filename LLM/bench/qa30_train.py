"""Train compact contrastive evidence rankers using public training sources only."""
import json
import random
import re
import time
from hashlib import sha256
import numpy as np

from qa30_freeze import DATA,PINS,output,require,read,save,digest,normalized
from evidence_reader import WIDTH,align,numbers,programs


# ------------------------=
# FUNC: partition
# DESC: Hold out complete articles or number-masked word problems for development.
# ------------------=
def partition(key):
    return sha256(key.encode()).digest()[0]<32


# ------------------------=
# FUNC: prose
# DESC: Contrast two different facts drawn from the same training paragraph.
# ------------------=
def prose(rng):
    articles=read(DATA/'train-v1.1.json')['data']
    rng.shuffle(articles)
    for article in articles:
        dev=partition(article['title'])
        for row in article['paragraphs']:
            text=' '.join(row['context'].split())
            if len(text)>1050:
                continue
            data=[(qa['question'],qa['answers'][0]['text']) for qa in row['qas'] if qa['answers']]
            for q,answer in data:
                distractors=[b for question,b in data if question!=q and b.lower() not in answer.lower()
                             and answer.lower() not in b.lower() and b.lower() not in q.lower()]
                if not distractors:
                    continue
                good=align(text,q,answer)
                bad=align(text,q,rng.choice(distractors))
                if good and bad:
                    yield dev,good[0],[bad[0]]


# ------------------------=
# FUNC: verified_steps
# DESC: Verify each annotation as integer arithmetic and require unique, disjoint operand provenance.
# ------------------=
def verified_steps(values,answer):
    rows=re.findall(r'<<([^<>]+)>>',answer)
    if len(rows) not in (1,2) or len(set(values))!=len(values):
        return
    steps=[]
    prior=None
    for row in rows:
        m=re.fullmatch(r'(\d{1,7})([+*/-])(\d{1,7})=(\d{1,8})',row.replace(' ','').replace(',',''))
        if not m:
            return
        a,b,v=int(m[1]),int(m[3]),int(m[4])
        op=m[2]
        if not a or not b or a==b or {'+':a+b,'-':a-b,'*':a*b,'/':a//b if a%b==0 else None}[op]!=v:
            return
        if prior is None:
            if a not in values or b not in values:
                return
            i,j=sorted((values.index(a),values.index(b)))
            steps.append((op,i,j))
        else:
            if prior not in (a,b) or prior in values:
                return
            c=b if prior==a else a
            if c not in values or values.index(c) in (i,j):
                return
            steps.append((op,values.index(c)))
        prior=v
    if answer.split('#### ')[-1].strip().replace(',','')==str(prior):
        return tuple(steps),prior


# ------------------------=
# FUNC: quantitative
# DESC: Train only on verified worked examples with one matching derivation.
# ------------------=
def quantitative():
    with (DATA/'gsm-train.jsonl').open() as stream:
        for line in stream:
            row=json.loads(line)
            text=row['question']
            values=numbers(text)
            if not values or not (proof:=verified_steps(values,row['answer'])):
                continue
            steps,target=proof
            candidates=list(programs(text,values))
            good=[f for v,s,f in candidates if v==target and s==steps]
            bad=[f for v,s,f in candidates if v!=target]
            if len(good)==1 and bad:
                yield partition(normalized(text)),good[0],bad


# ------------------------=
# FUNC: generated
# DESC: Supplement sparse supervision with verified contrasts under role and wording changes.
# ------------------=
def generated():
    rng=random.Random(30035)
    for name in ['Lea','Avin','Ken','Sana','Rae','Jon','Devan','Pat','Cole','Pia']:
        for noun in ['tokens','coins','seeds','books','balls','stickers','cards','stamps','tickets','bottles']:
            a,b=rng.sample(range(3,21),2)
            if b>a:
                a,b=b,a
            c=a*b
            for pattern,y in [
                ('{n} has {a} {u}. Kim has {b} {u}. How many {u} do they have together?',a+b),
                ('{n} had {a} {u} and received {b} more. How many {u} does {n} have now?',a+b),
                ('{n} gave away {b} {u} and had {a} left. How many {u} did {n} have at first?',a+b),
                ('{n} has {b} red and {a} blue {u}. How many {u} are there in total?',a+b),
                ('{n} had {a} {u}. Then {n} lost {b}. How many {u} are left?',a-b),
                ('{n} has {b} {u}. Kim has {a}. How many more {u} does Kim have than {n}?',a-b),
                ('{n} now has {a} {u} after getting {b} more. How many {u} did {n} have before?',a-b),
                ('{n} had {a} {u} and sold {b}. How many {u} remain?',a-b),
                ('{n} has {a} boxes with {b} {u} each. How many {u} are there altogether?',c),
                ('There are {a} {u} per bag. How many {u} are in {b} bags?',c),
                ('{n} buys {a} {u} for {b} dollars each. How much does it cost in all?',c),
                ('{n} shares {c} {u} equally among {b} friends. How many {u} does each get?',a),
                ('{n} puts {c} {u} into bags of {b} {u} each. How many bags are needed?',a),
                ('{n} paid {c} dollars for {a} {u}. How much did each one cost?',b)]:
                text=pattern.format(n=name,u=noun,a=a,b=b,c=c)
                candidates=list(programs(text,numbers(text)))
                good=[f for v,s,f in candidates if v==y]
                if len(good)==1:
                    yield False,good[0],[f for v,s,f in candidates if v!=y]


# ------------------------=
# FUNC: fit
# DESC: Train a pairwise logistic ranker against the strongest current wrong hypothesis.
# ------------------=
def fit(source,rng,epochs,threshold):
    train,dev=[],[]
    for held,good,bad in source:
        (dev if held else train).append([np.asarray(f,dtype=np.int32) for f in [good,*bad]])
    require(len(dev)>25 and len(train)>500)
    w=np.zeros(WIDTH)
    acc=np.ones(WIDTH)
    for _ in range(epochs):
        rng.shuffle(train)
        for row in train:
            bad=max(row[1:],key=lambda f:w[f].sum())
            pos,neg=set(row[0]),set(bad)
            delta=w[row[0]].sum()-w[bad].sum()
            g=1/(1+np.exp(np.clip(delta,-24,24)))
            for idx,sign in [(list(pos-neg),1),(list(neg-pos),-1)]:
                acc[idx]+=g*g
                w[idx]+=sign*.085*g/np.sqrt(acc[idx])
    w=w.astype('<f4')
    results=np.array([float(w[r[0]].sum()-max(w[v].sum() for v in r[1:])) for r in dev])
    stats=dict(train=len(train),dev=len(dev),active=int(np.count_nonzero(w)),top=int(sum(results>0)),
               confident_correct=int(sum(results>=threshold)))
    return w,stats


# ------------------------=
# FUNC: train
# DESC: Seal both arrays and their development summaries without opening test artifacts.
# ------------------=
def train(out):
    start=time.process_time()
    for name in ['train-v1.1.json','gsm-train.jsonl']:
        require(digest(DATA/name)==PINS[name])
    rng=random.Random(30032)
    pairs=list(prose(rng))
    rng.shuffle(pairs)
    first,lang=fit(pairs[:26000],rng,2,.30)
    print(lang,flush=True)
    natural=list(quantitative())
    second,math=fit(natural+list(generated()),rng,3,.50)
    print(math,flush=True)
    path=out/'evidence.bin'
    with path.open('xb') as f:
        f.write(first.tobytes()+second.tobytes())
    stats=dict(language=lang,math=math,natural_math=len(natural),cpu=time.process_time()-start,
               bytes=path.stat().st_size,pin=digest(path))
    save(out,'fit',stats)
    print(stats)


if __name__=='__main__':
    train(output())
