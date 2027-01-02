"""CPU continuation of General. The optimizer has no access to the evaluation suites."""
from bench.archive_paths import run_file
from collections import defaultdict
import hashlib
import json
import math
import os
import random
import resource
import sys
import time

import torch
import torch.nn.functional as F

from corpus import words
from core_train import backbone, digest
from dialogue import expanded
from general import CAPACITY
from train import ROOT, Ariaes, SPECIAL, WIDTH, LIMIT, batch, objective, export

BASE = ROOT/'artifacts/general'
SEED = 411731
STEPS = 2400
FIRST = ROOT/"bench/results/cognition/first"
BINARY = ' A) Yes B) No. Answer A or B.'
DIRECTIONS = 'north east south west'.split()
LETTERS = 'abcdefghijklmnopqrstuvwxyz'
# The end words of each chain never occur together in a training example.
CHAINS = [line.split() for line in """
large big huge
little small tiny
swift fast quick
glad happy joyful
miserable sad unhappy
furious angry mad
scared afraid frightened
silent quiet hushed
simple easy effortless
difficult hard tough
rapid speedy brisk
clever smart intelligent
finish end complete
begin start commence
select choose pick
repair fix mend
assist help aid
purchase buy acquire
reply answer respond
observe see notice
present gift offering
road path route
mistake error blunder
stone rock pebble
chilly cold frosty
warm hot heated
powerful strong mighty
ancient old aged
lovely beautiful pretty
accurate correct right
false wrong incorrect
near close nearby
vacant empty unoccupied
wealthy rich affluent
strange odd unusual
speak talk converse
rest sleep slumber
build make create
join link connect
calm peaceful tranquil
""".strip().splitlines()]

# ------------------------=
# FUNC: lessons
# DESC: Pair true and counterfactual claims, varying placement and surface form independently.
# ------------------=
def lessons():
    rng = random.Random(SEED)
    for i, chain in enumerate(CHAINS):
        for a,b in (chain[:2],chain[1:]):
            for left,right in [(a,b),(b,a)]:
                for form in ['does {} mean the same as {}','are {} and {} similar words',
                             'is {} another word for {}','do {} and {} have a similar meaning',
                             'is {} similar in meaning to {}','can {} mean {}']:
                    other = rng.choice(rng.choice(CHAINS[:i]+CHAINS[i+1:]))
                    for value in [right,other]:
                        yield 'language',form.format(left,value)+BINARY,'A' if value==right else 'B'
        for w in [chain[0],chain[-1]]:
            for form in ['another word for {}','what does {} mean','give a similar word for {}',
                         'what is a word like {}','one word similar to {}']:
                yield 'meaning',form.format(w),chain[1]
    for cycle in [DIRECTIONS, 'up right down left'.split()]:
        for i,d in enumerate(cycle):
            for shift,turn in enumerate(['straight','right','around','left']):
                dest = cycle[(i+shift)%4]
                for form in ['facing {} turn {}','point {} then turn {}','start facing {} and turn {}',
                             'i face {} and turn {}','the arrow points {} then turns {}',
                             'face {} and go {}','from {} turn {}','you face {} then turn {}']:
                    start = form.format(d,turn)
                    for ending in ['what direction now','which way do i face','where does it point','now facing']:
                        yield 'direction',start+' '+ending,dest
                    for pos in [dest,rng.choice([x for x in cycle if x!=dest])]:
                        for ending in ['now facing {}','do i face {}','does it point {}']:
                            yield 'spatial',start+' '+ending.format(pos)+BINARY,'A' if pos==dest else 'B'
    for labels in [LETTERS,'red blue pink yellow cyan white black green purple orange'.split()]:
        for _ in range(3500):
            sequence = rng.sample(list(labels),rng.randint(2,7))
            other = rng.choice([x for x in labels if x not in sequence])
            template = rng.choice(['was {} in the sequence {}','is {} in the list {}','does {} appear in {}',
                                   'is {} among {}','can you find {} in {}','is {} one of {}'])
            for item in [rng.choice(sequence),other]:
                yield 'membership',template.format(item,' '.join(sequence))+BINARY,'A' if item in sequence else 'B'
            for k in [0,-1]:
                order = 'first' if k==0 else 'last'
                prefix = rng.choice(['show the {} of {}','give the {} item in {}','which is {} in {}',
                                     'what is {} in the list {}'])
                yield 'copy',prefix.format(order,' '.join(sequence)),sequence[k]
                for item in [sequence[k],rng.choice([x for x in sequence if x!=sequence[k]])]:
                    yield 'position',f'is {item} {order} in {" ".join(sequence)}'+BINARY,'A' if item==sequence[k] else 'B'

# ------------------------=
# FUNC: transfer_lessons
# DESC: Vary clause boundaries, lengths and symbol types. Teach composed moves without test prompts.
# ------------------=
def transfer_lessons():
    rng = random.Random(SEED+1)
    for directions in [DIRECTIONS,"up right down left".split()]:
        for i,d in enumerate(directions):
            for t,n in [('left',-1),('right',1),('around',2),('straight',0)]:
                for second,m in [('',0),('left',-1),('right',1),('around',2)]:
                    target = directions[(i+n+m)%4]
                    for prefix in [f'i am facing {d}',f'we face {d}',f'the arrow points {d}',
                                   f'you face {d}',f'facing {d}',f'point {d}']:
                        for verb in ['turn','then turn','and turn','i turn']:
                            prompt = f'{prefix} {verb} {t}'
                            if second:
                                prompt += ' then turn '+second
                            yield 'compose',prompt+' what direction now',target
                            for value in [target,rng.choice([x for x in directions if x!=target])]:
                                end = rng.choice(['do we face','am i facing','is it facing','are you facing','now pointing'])
                                yield 'verify',f'{prompt} {end} {value}'+BINARY,'A' if value==target else 'B'
    for alphabet in [list(LETTERS),list('0123456789'),
                     'tree key pen star cap car train rock book cup leaf table disk moon bus box'.split(),
                     'ada ben cleo dan eve finn gia hugo iris jay kai leah max nora omar pia'.split()]:
        for _ in range(1900):
            seq = rng.sample(alphabet,rng.randint(3,min(15,len(alphabet)-1)))
            absent = rng.choice([x for x in alphabet if x not in seq])
            form = rng.choice(['is {} in this list {}','find {} in the sequence {}',
                               'was {} in the sequence {}','is {} among the items {}',
                               'does this list contain {} {}','is {} in the sequence {}'])
            for value in [rng.choice(seq),absent]:
                yield 'search',form.format(value,' '.join(seq))+BINARY,'A' if value in seq else 'B'
            k = rng.choice([0,-1])
            order = 'first' if k==0 else 'last'
            form = rng.choice(['is {} the {} item in {}','was {} {} in {}','does {} come {} in {}',
                               'is {} {} in the list {}'])
            for value in [seq[k],rng.choice([x for x in seq if x!=seq[k]])]:
                yield 'endpoints',form.format(value,order,' '.join(seq))+BINARY,'A' if value==seq[k] else 'B'
            yield 'extract',f'give the {order} of {" ".join(seq)}',seq[k]

# ------------------------=
# FUNC: corpus
# DESC: Reindex the full replay set and reserve a deterministic disjoint calibration sample.
# ------------------=
def corpus(extended=True):
    original, data = expanded(True,True)
    clean = {tuple(words(p,True)) for rows in data.values() for _,_,p in rows}
    unique = {}
    from itertools import chain
    for group,q,a in chain(lessons(),transfer_lessons() if extended else ()):
        key = tuple(words(q,True))
        if key in clean:
            continue
        if key in unique and unique[key][1]!=a:
            raise ValueError(q)
        unique[key] = group,a,q
    parts = set(original[len(SPECIAL):])
    for key,(_,a,_) in unique.items():
        parts.update(key)
        parts.update(words(a))
    vocab = SPECIAL+sorted(parts)
    if len(vocab)>CAPACITY:
        raise ValueError((len(vocab),sorted(parts-set(original))))
    ids = {w:i for i,w in enumerate(vocab)}
    mapping = [ids[w] for w in original]
    train,cal = defaultdict(list),[]
    for (split,g),rows in data.items():
        if split!='train':
            continue
        for idx,(x,y,p) in enumerate(rows):
            row = ([mapping[t] for t in x],y if g=='image' else [mapping[t] for t in y],p)
            (cal if g!='image' and idx%23==0 else train[g]).append(row)
    replay = list(train)
    for key,(g,a,q) in unique.items():
        row = ([2]+[ids[t] for t in key]+[3],[ids[t] for t in words(a)]+[4],q)
        assert len(row[0])+len(row[1])<=LIMIT and g not in replay
        (cal if int(hashlib.sha256(' '.join(key).encode()).hexdigest(),16)%17==0 else train[g]).append(row)
    return original,vocab,mapping,train,replay,cal

# ------------------------=
# FUNC: fingerprint
# DESC: Bind the optimization stream to ordered token IDs and group boundaries.
# ------------------=
def fingerprint(groups):
    return hashlib.sha256(json.dumps({g:[(x,y) for x,y,_ in rows] for g,rows in groups.items()},
                                     separators=(',',':')).encode()).hexdigest()

# ------------------------=
# FUNC: train_model
# DESC: Continue the quantized backbone with replay, masked generation and lexical alignment.
# ------------------=
def train_model(first=False,recall=False):
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    rng = random.Random(SEED)
    chains = CHAINS
    if recall:
        from recall import continuation, symbol_loss, EXTRA
        initial,vocab,mapping,train,replay,cal = continuation()
        parent = ROOT/'artifacts/cognition'
        chains = CHAINS+EXTRA
    else:
        original,vocab,mapping,train,replay,cal = corpus(not first)
        parent = BASE if first else FIRST
        initial = original if first else corpus(False)[1]
    base = backbone(initial,run_file(parent))
    if not first and not recall:
        mapping = [vocab.index(piece) for piece in initial]
    steps,rate = (3200,.00085) if first else (STEPS,.00046)
    if recall:
        steps,rate = 2800,.00055
    net = Ariaes(len(vocab)).cpu()
    with torch.no_grad():
        for p,q in zip(net.parameters(),base.parameters(),strict=True):
            if p.shape==q.shape:
                p.copy_(q)
            else:
                p[mapping] = q
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir(parents=True)
    counts = {k:len(v) for k,v in train.items()}
    print(out,len(vocab),counts)
    optimizer = torch.optim.AdamW(net.parameters(),lr=.0007,weight_decay=.015)
    pairs = torch.tensor([(vocab.index(a),vocab.index(b)) for triple in chains
                          for a,b in zip(triple,triple[1:])])
    tokens = 0
    losses = []
    for i in range(steps):
        r = rng.random()
        if recall and r < .46:
            g = 'symbols'
        elif recall and r < .59:
            g = 'language'
        elif r < (.72 if recall else .32 if first else .20):
            g = rng.choice(replay)
        elif not first and r < (.76 if recall else .30):
            g = 'order'
        elif not first and r < (.90 if recall else .78):
            g = rng.choices(['compose','verify','search','endpoints','extract'],weights=[17,29,27,17,10])[0]
        else:
            g = rng.choices(
                ['language','meaning','direction','spatial','membership','position','copy'],
                weights=[17,8,12,14,23,14,12])[0]
        rows = rng.choices(train[g],k=24 if g in replay else (40 if first else 36))
        tokens += sum(len(x)+len(y) for x,y,_ in rows)
        optimizer.param_groups[0]['lr'] = rate*(.10+.90*math.cos(i/steps*math.pi/2)**2)
        optimizer.zero_grad(set_to_none=True)
        if g=='symbols':
            loss = symbol_loss(net,*batch(rows,False),rows)
        elif g=='image':
            loss = objective(net,rows,True)
        else:
            x,y = batch(rows,False)
            h = net.layers(net.token(x)+net.position.weight[:x.shape[1]])
            loss = F.cross_entropy(net.output(F.rms_norm(h[y!=0],(WIDTH,),eps=1e-5)),y[y!=0])
            if g in ('language','meaning'):
                a,b = F.normalize(net.token(pairs),dim=-1).unbind(1)
                loss = loss+.4*(1-(a*b).sum(1)).mean()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(),1.,error_if_nonfinite=True)
        optimizer.step()
        losses.append(loss.item())
        if (i+1)%200==0:
            print(i+1,round(sum(losses[-200:])/200,5),round(time.monotonic()-start,1))
    (out/'ariaes.bin').write_bytes(export(net,vocab))
    report = dict(build=out.name,device=str(net.token.weight.device),threads=torch.get_num_threads(),
                  torch=torch.__version__,seed=SEED,steps=steps,tokens=tokens,vocab=len(vocab),
                  counts=counts,calibration=len(cal),train_sha256=fingerprint(train),
                  parameters=sum(p.numel() for p in net.parameters()),sha256=digest(out/'ariaes.bin'),
                  parent=digest(run_file(parent)),seconds=round(time.monotonic()-start,2),
                  rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    (out/'training.json').write_text(json.dumps(report,indent=2)+'\n')
    backbone(vocab,out/'ariaes.bin')
    print(report)

if __name__=='__main__':
    if sys.argv[1:] not in ([],['--first'],['--recall']):
        raise SystemExit('expected --first or --recall')
    train_model(first="--first" in sys.argv,recall="--recall" in sys.argv)
