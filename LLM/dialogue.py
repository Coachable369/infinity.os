"""Original dialogue and reasoning supervision. No personal data or external model outputs."""
from collections import defaultdict
from itertools import permutations
import hashlib
import random
import time
import os
import json
import math
import resource
import sys
import argparse

import torch
from train import Ariaes, ROOT, SPECIAL, words, examples, objective, export, WIDTH, LIMIT
from core_train import backbone, digest, dataset

# ------------------------=
# FUNC: additions
# DESC: Generate disjoint wording, entity permutations and conversational continuations.
# ------------------=
def additions():
    for line in (ROOT/'data/dialogue.tsv').read_text().splitlines():
        topic, definition, example = line.split('\t')
        for prefix in ('what is','explain','define','describe','tell me about','help me understand',
                       'please explain','can you explain','how would you describe','what exactly is',
                       'in simple terms explain','could you explain','teach me about','what does it mean'):
            yield 'train','concept',prefix+' '+topic,definition
        yield 'val','concept','please describe '+topic,definition
        for follow in ('give me an example','show me an example','what is an example','for example',
                       'why is that useful','can you give an example','give an example','how is it used',
                       'what about an example','can you show me','example','how does that work'):
            yield 'train','follow',topic+' then '+follow,example
        yield 'val','follow',topic+' then could you give an example',example
    for forms,answer in [
        ('i had a tough day|today was difficult|i feel terrible|i am having a rough day|i had a rough day|i am struggling|i had a bad day can we talk|i need to talk|i feel awful|can we talk',
         "I'm here. Do you want to tell me what happened?"),
        ('i need help deciding|help me choose|i have a decision to make|i am unsure|i cannot decide|i need some advice',
         "What are your options, and what matters most to you?"),
        ('i am excited about my project|i finished a project|i did it|it finally works|i solved it|i made it work',
         "Nice work! What made the difference?"),
        ('i am stuck|i am stuck on some code|my program is broken|help me debug|my code does not work|my program crashed',
         "What did you expect to happen, and what happened instead?"),
        ('help me plan my day|i have a busy day|i need a plan|where should i start|help me prioritize|i have too many tasks',
         "What has to be done today? We can start with the most urgent task."),
        ('how do i get to my files|where are my files|help me find my documents|show me my files|how do i access my files|where can i browse my files',
         'Press Ctrl+Shift+E to open Home in File Navigator.'),
        ('what can you remember|do you have memory|do you remember me|how long do you remember things|what do you know about me',
         'I can use details from this conversation. Reset the chat to clear them.'),
        ('tell me more|what do you mean|give me an example|what about it|can you explain that|what was that about',
         'Which topic do you mean?')]:
        for prompt in forms.split('|'):
            for prefix in ('','hey ','please ','ariaes ','well ','actually '):
                yield 'train','social',prefix+prompt,answer
    people='ada ben cleo dan eve finn gia hugo iris jay kai leah max nora omar pia'.split()
    triples=list(permutations(people,3))
    random.Random(814).shuffle(triples)
    for i,(a,b,c) in enumerate(triples):
        rel,query=('older','oldest') if i%2 else ('taller','tallest')
        left,right=f'{a} is {rel} than {b}',f'{b} is {rel} than {c}'
        if i%4<2:
            left,right=right,left
        yield ('val' if i%17==0 else 'train'),'order',f'{left} and {right} who is {query}',a
    colors='red green blue white yellow purple orange black pink silver gray brown'.split()
    for i,(first,second) in enumerate(permutations(colors,2)):
        for item in ('box','key','bag','book','cup','ball','hat','door'):
            yield ('val' if item=='door' else 'train'),'recall',f'the {item} is {first} then actually it is {second} then what color is the {item}',second
    for i in range(1,21):
        for j in range(1,21):
            for noun in ('apples','books','pens','coins','oranges','tickets','cards','marbles'):
                yield ('val' if noun=='marbles' else 'train'),'stories',f'i have {i} {noun} and get {j} more how many do i have',str(i+j)

# ------------------------=
# FUNC: expanded
# DESC: Fit word IDs on the training split only and retain every existing token and held-out split.
# ------------------=
def expanded(general=False, contrast=False):
    rows=list(examples())
    reserved={tuple(words(p,True)) for _,g,p,_ in rows if g!='image'}
    rows.extend(row for row in additions() if tuple(words(row[2],True)) not in reserved)
    if general:
        from general import augment
        augment(rows, words, contrast)
    seen=set()
    parts=set()
    for split,g,p,y in rows:
        if split=='train':
            pieces=words(p,True)
            seen.add((g=='image',tuple(pieces)))
            parts.update(pieces)
            if g!='image':
                parts.update(words(y))
    vocab=SPECIAL+sorted(parts)
    ids={w:i for i,w in enumerate(vocab)}
    from general import CAPACITY
    if len(vocab)>CAPACITY:
        raise ValueError(f'{len(vocab)} exceeds vocabulary capacity')
    data=defaultdict(list)
    for split,g,p,y in rows:
        pieces=words(p,True)
        if split=='val' and (g=='image',tuple(pieces)) in seen:
            raise ValueError('duplicate validation prompt: '+p)
        x=[5 if g=='image' else 2]+[ids.get(w,1) for w in pieces]+[3]
        target=list(y) if g=='image' else [ids[w] for w in words(y)]+[4]
        assert len(x)+len(target)<=LIMIT
        data[split,g].append((x,target,p))
    return vocab,data

# ------------------------=
# FUNC: main
# DESC: Remap existing embedding rows by spelling, train mixed dialogue/replay batches and stage int8 weights.
# ------------------=
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--contrast',action='store_true',help='continue from the first general checkpoint')
    parser.add_argument('--general',action='store_true')
    parser.add_argument('--steps',type=int,default=2500)
    parser.add_argument('--threads',type=int,default=4)
    args=parser.parse_args()
    if args.steps<1 or args.threads<1:
        parser.error('positive steps and threads required')
    start=time.monotonic()
    torch.set_num_threads(args.threads)
    torch.set_num_interop_threads(1)
    torch.manual_seed(3217)
    rng=random.Random(3217)
    args.general |= args.contrast
    vocab,data=expanded(args.general, args.contrast)
    if args.contrast:
        original,_=expanded(True)
        base=backbone(original, ROOT/'bench/results/general/first/ariaes.bin')
    elif args.general:
        original,_=expanded()
        base=backbone(original, ROOT/'artifacts/dialogue/ariaes.bin')
    else:
        original,_=dataset()
        base=backbone(original)
    net=Ariaes(len(vocab)).cpu()
    lookup={w:i for i,w in enumerate(vocab)}
    with torch.no_grad():
        for p,q in zip(net.parameters(),base.parameters()):
            if p.shape==q.shape:
                p.copy_(q)
            else:
                p[[lookup[w] for w in original]]=q
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    counts={'/'.join(k):len(v) for k,v in data.items()}
    print(folder,len(vocab),counts)
    groups=['os','chat','code','math','concept','follow','social','order','recall','stories','image']
    weights=[8,7,10,9,16,18,8,10,5,6,3]
    if args.general:
        groups+=['world','illustrate','inquiry','conversation','location','less','addition','series']
        weights=[7,6,10,9,6,4,4,21,4,15,2,19,20,12,16,7,12,14,8]
    if args.contrast:
        groups+=['contrast','wide']
        weights=[10,6,12,16,5,4,3,8,4,9,2,9,10,9,16,6,11,14,24,32,10]
    opt=torch.optim.AdamW(net.parameters(),lr=.0007,weight_decay=.02)
    tokens=0
    for i in range(args.steps):
        g=rng.choices(groups,weights=weights)[0]
        rows=rng.choices(data['train',g],k=24)
        tokens+=sum(len(x)+len(y) for x,y,_ in rows)
        opt.param_groups[0]['lr']=(.0005 if args.contrast else .00085)*(.12+.88*math.cos(i/args.steps*math.pi/2)**2)
        opt.zero_grad(set_to_none=True)
        if args.general and g!='image':
            # Only project positions with answer targets. Prompt activations still receive gradients.
            from train import batch
            import torch.nn.functional as F
            x,y=batch(rows,False)
            h=net.layers(net.token(x)+net.position.weight[:x.shape[1]])
            loss=F.cross_entropy(net.output(F.rms_norm(h[y!=0],(WIDTH,),eps=1e-5)),y[y!=0])
        else:
            loss=objective(net,rows,g=='image')
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(),1.,error_if_nonfinite=True)
        opt.step()
        if (i+1)%200==0:
            print(i+1,g,round(loss.item(),5),round(time.monotonic()-start,1))
    blob=export(net,vocab)
    (folder/'ariaes.bin').write_bytes(blob)
    files=['dialogue.py','data/dialogue.tsv','train.py','core_train.py','corpus.py','data/guide.tsv','artifacts/ariaes.bin']
    if args.general:
        from general import FILES
        files+=FILES+['general.py','artifacts/dialogue/ariaes.bin','bench/transfer.json','bench/scenarios.json']
    if args.contrast:
        files.append('bench/results/general/first/ariaes.bin')
    report=dict(contrast=args.contrast,general=args.general,build=folder.name,seed=3217,torch=torch.__version__,device=str(net.token.weight.device),
                threads=args.threads,steps=args.steps,vocab=len(vocab),counts=counts,tokens=tokens,
                parameters=sum(p.numel() for p in net.parameters()),bytes=len(blob),sha256=hashlib.sha256(blob).hexdigest(),
                inputs={k:digest(ROOT/k) for k in files},seconds=round(time.monotonic()-start,2),
                rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    (folder/'training.json').write_text(json.dumps(report,indent=2)+'\n')
    print(report)

if __name__=='__main__':
    main()
