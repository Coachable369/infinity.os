"""Train sparse arithmetic program selection on worked training examples and controlled contrasts."""
from collections import Counter
import json
import time
import random
import numpy as np

from qa30_train import partition,verified_steps,numbers,normalized,DATA,PINS,require,digest,output,save
from quantity_reader import WIDTH,hypotheses,LIMIT


# ------------------------=
# FUNC: examples
# DESC: Use a separate masked-text validation fold and require arithmetic provenance for supervision.
# ------------------=
def examples():
    with (DATA/'gsm-train.jsonl').open() as f:
        for line in f:
            r=json.loads(line)
            text=r['question']
            values=numbers(text)
            if values and (verified:=verified_steps(values,r['answer'])):
                yield partition(normalized(text)),text,verified[0]
    rng=random.Random(313)
    objects='lids gems plums tiles crates shells labels bolts beads apples pens'.split()
    for _ in range(32):
        a,b,d=rng.sample(range(3,19),3)
        a,b=max(a,b),min(a,b)
        c=a*b
        n,m=rng.sample('Kim Ari Emma Basil Theo Ilya Chloe Sam Gwen'.split(),2)
        u,v=rng.sample(objects,2)
        for op,s in [
            ('+',f'{n} bought {a} {u} and later got {b} more. How many {u} did {n} buy in all?'),
            ('+',f'{n} has {b} {u}. {m} has {a} {u}. How many {u} do they have together?'),
            ('+',f'{n} lost {b} {u} and has {a} remaining. How many were there at the beginning?'),
            ('+',f'{n} has {a} {u} and {m} has {b} more than {n}. How many {u} does {m} have?'),
            ('+',f'{n} gave away {a} {u} and had {b} left. How many did {n} have before?'),
            ('+',f'The first shelf holds {b} {u} and the second holds {a}. How many {u} are there altogether?'),
            ('-',f'{n} had {a} {u}. {n} sold {b}. How many {u} are left?'),
            ('-',f'{n} has {b} {u} while {m} has {a}. How many more {u} does {m} have than {n}?'),
            ('-',f'{n} collected {a} {u}. {m} collected {b} fewer. How many {u} did {m} collect?'),
            ('-',f'{n} was given {b} {u}. There are now {a} {u}. How many were there at first?'),
            ('-',f'{n} needs {a} {u} but has only {b}. How many more {u} are needed?'),
            ('-',f'There were {a} {u}. Now {b} remain. How many {u} were removed?'),
            ('-',f'A person paid {a} dollars and got {b} dollars back. How much did the purchase cost?'),
            ('-',f'{n} earned {a} dollars then spent {b} dollars on {u}. How much money remains?'),
            ('*',f'{n} fills {b} baskets with {a} {u} each. How many {u} does {n} have in total?'),
            ('*',f'Every tray has {a} {u}. How many {u} are on {b} trays?'),
            ('*',f'{n} makes {b} {u} per day for {a} days. How many {u} were made?'),
            ('*',f'If {n} buys {a} {u} at {b} dollars each how much does it cost?'),
            ('*',f'It takes {a} minutes to fill a tank. How long does it take to fill {b} tanks in sequence?'),
            ('/',f'{n} divides {c} {u} equally between {b} people. How many does each person receive?'),
            ('/',f'{n} has {c} {u} in piles of {a}. How many piles are there?'),
            ('/',f'{a} boxes hold {c} {u} in equal shares. How many {u} are in each box?'),
            ('/',f'{n} made {c} {u} at a rate of {b} per hour. How many hours did it take?'),
            ('/',f'{n} pays {c} dollars for {b} identical {u}. How much did each cost?')]:
            yield False,s,((op,0,1),)
        for s,steps in [
            (f'{n} had {a} {u} and {d} {v}. {n} gave {b} {u} to {m}. How many {u} are left?',(('-',0,2),)),
            (f'{n} owns {d} {v} and {a} {u}. {m} has {b} {u}. How many {u} do they have together?',(('+',1,2),)),
            (f'{n} has {a} {u} and {d} {v}. {m} has {b} {u}. How many more {u} does {n} have?',(('-',0,2),)),
            (f'{n} buys {b} boxes of {a} {u} each and gives away {d} {u}. How many {u} remain?',(('*',0,1),('-',2))),
            (f'{n} picked {b} {u} then {d} more and finally {a}. How many {u} did {n} pick in all?',(('+',0,1),('+',2))),
            (f'{n} had {c} {u}. {n} sold {a} and lost {b}. How many {u} are left?',(('-',0,1),('-',2))),
            (f'{n} had {a} {u} and received {b} boxes of {d} {u} each. How many {u} are there now?',(('*',1,2),('+',0)))]:
            if b*a>d:
                yield False,s,steps


# ------------------------=
# FUNC: train
# DESC: Minimize conditional cross entropy across all competing programs with diagonal adaptive updates.
# ------------------=
def train(out):
    start=time.process_time()
    require(digest(DATA/'gsm-train.jsonl')==PINS['gsm-train.jsonl'])
    train,dev=[],[]
    for held,text,good in examples():
        choices=list(hypotheses(text,numbers(text)))
        require(sum(s==good for v,s,f in choices)==1)
        features=np.array([i for v,s,f in choices for i in f],dtype=np.int32)
        lengths=np.array([len(f) for v,s,f in choices])
        offsets=np.cumsum(lengths)-lengths
        target=next(i for i,(v,s,f) in enumerate(choices) if s==good)
        (dev if held else train).append((features,offsets,lengths,target,[v for v,s,f in choices]))
    require(len(train)>1000 and len(dev)>25)
    w=np.zeros(WIDTH)
    acc=np.ones_like(w)
    rng=random.Random(31004)
    for _ in range(9):
        rng.shuffle(train)
        for f,o,l,y,vs in train:
            logits=np.add.reduceat(w[f],o)
            prob=np.exp(logits-logits.max())
            prob/=prob.sum()
            prob[y]-=1
            idx,rev=np.unique(f,return_inverse=True)
            grad=np.bincount(rev,weights=np.repeat(prob,l))
            acc[idx]+=grad**2
            w[idx]-=.035*grad/np.sqrt(acc[idx])
    w=w.astype('<f4')
    tally=Counter()
    for f,o,l,y,vs in dev:
        z=np.add.reduceat(w[f],o)
        winner=int(z.argmax())
        competing=[score for score,v in zip(z,vs) if v!=vs[winner]]
        accepted=bool(competing and z[winner]-max(competing)>=LIMIT)
        tally.update(program=int(winner==y),numeric=int(vs[winner]==vs[y]),accepted=int(accepted),
                     accepted_correct=int(accepted and vs[winner]==vs[y]))
    artifact=out/'quantity.bin'
    with artifact.open('xb') as stream:
        stream.write(w.tobytes())
    stats=dict(train=len(train),dev=len(dev),active=int(np.count_nonzero(w)),cpu=time.process_time()-start,
               held=dict(tally),pin=digest(artifact))
    save(out,'training',stats)
    print(stats)


if __name__=='__main__':
    train(output())
