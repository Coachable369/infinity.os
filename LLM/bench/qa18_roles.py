"""Multitask adaptation from the locally trained predicate head. No test generator imports."""
import random
import time
import resource
import shutil
from qa14_base import ROOT,require,output,save
from qa18_fit import phrases,validate,PEOPLE,OBJECTS,NAMES,DATA
from nsg_model import *

START=ROOT/'runs/20270101T093805814503Z-53046/encoder.bin'
PIN='b96a2bfa7a98b688a532d197dc5171eb6fd2ec279cd72f03b857a4cb74982fe6'

# ------------------------=
# FUNC: language
# DESC: Produce diverse annotated phrases and clauses with span and reference supervision.
# ------------------=
def language(n=3200):
    rng=random.Random(340197)
    terms=[phrase for label,forms in DATA.items() for phrase in forms.split('|')]
    for i in range(n):
        a,b,c=rng.sample(NAMES,3)
        predicate=rng.choice(terms)
        noun=rng.choice(PEOPLE+OBJECTS)
        pro=rng.choice(['she','he','it','they'])
        adj=rng.choice('small black dark thin white fast cold wet large bright old high'.split())
        left,right=rng.sample(OBJECTS,2)
        templates=[
            f'{a} is a {noun}',f'{a} is {adj}',f'the {left} {predicate} the {right}',
            f'{a} {predicate} {b}',f'{a} {predicate} {b} and {b} {predicate} {c}',
            f'{pro.capitalize()} {predicate} {a}',f'{a} {predicate} {b} if {c} is enabled',
            f'was {a} {predicate} {b}',f'every {left} {predicate} a {right}',
            f'{a} {predicate} {b} but {c} never {predicate} {a}',f'{a} may {predicate} {b}',
            f'{a} is a {noun} . {pro} {predicate} {b}',f'{a} is {adj} . {a} {predicate} {c}',
            f'could {a} have {predicate} {b}',f'{a} was {predicate} {b} by noon',
            f'{a} {predicate} {b} because {b} {predicate} {c}',f'{a} did not {predicate} {c}',
            f'{a} , a {noun} , {predicate} {b}',f'no {left} {predicate} the {right}',
            f'{a} {predicate} {b} . the {noun} {predicate} {c}',f'{a} is the {noun}']
        row=tokens(templates[i%len(templates)])
        types=[]
        for j,w in enumerate(row):
            v=w.lower()
            role=0
            if w in (a,b,c) or (v in (left,right) and i%len(templates) in (2,8,18)):
                role=1
            elif v in ('he','she','it','they'):
                role=2
            elif v==noun and v in PEOPLE+OBJECTS and j and row[j-1] in ('a','the'):
                role=4 if noun in PEOPLE else 5
            elif v==adj:
                role=3
            elif v in ('no','every','some','each','all'):
                role=6
            elif v in ('may','not','never','if','could'):
                role=7
            types.append(role)
        yield row,types

# ------------------------=
# FUNC: train
# DESC: Fit entity and referent-type prediction while replaying predicate directions.
# ------------------=
def train(out):
    require(shutil.disk_usage(ROOT).free>536870912)
    net=restore(START,PIN).train()
    now=time.process_time()
    data=list(language())
    rng=random.Random(71234)
    replay=list(phrases())
    opt=torch.optim.AdamW(net.parameters(),lr=.002)
    losses=[]
    for epoch in range(6):
        rng.shuffle(data)
        for i in range(0,len(data),64):
            batch=data[i:i+64]
            x=pack([s for s,t in batch])
            y=torch.tensor([t+[-100]*(x.size(1)-len(t)) for s,t in batch])
            z=net(x)
            tag=F.cross_entropy(net.tags(z).transpose(1,2),y)
            ref=y.clone()
            ref[:]=-100
            ref[y==4]=1
            ref[y==5]=2
            ref[y==3]=0
            aux=F.cross_entropy(net.reference(z).transpose(1,2),ref) if (ref>=0).any() else 0.
            sim=rng.sample(replay,40)
            a=net.relation(net.project(pack([s for s,k in sim])))
            loss=tag+.35*aux+F.cross_entropy(a,torch.tensor([k for s,k in sim]))
            opt.zero_grad()
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(),1.)
            opt.step()
        losses.append(float(loss.detach()))
    tests=['Fara is near Ren','Paco was lifted by Brin','Dara is a doctor','It is below Nila',
           'The jar contains the box','Milo is a robot','Vera is dark','Eden powers Lina']
    desired=[[0,3],[0,4],[0],[3],[1,4],[0],[0],[0,2]]
    xs=[tokens(q) for q in tests]
    with torch.inference_mode():
        z=net(pack(xs))
        tags=net.tags(z).argmax(-1)
        found=[[j for j in range(len(row)) if int(tags[i,j])==1] for i,row in enumerate(xs)]
        checks=validate(net)
        refs=[int(net.reference(z)[i,3].argmax()) for i in (2,5)]
    pin=write(net,out/'roles.bin')
    report=dict(pin=pin,loss=losses,entities=found,desired=desired,refs=refs,train=len(data),
        cpu=time.process_time()-now,rss=resource.getrusage(0).ru_maxrss,relation=sum(k==v for q,k,v in checks),
        parameters=sum(p.numel() for p in net.parameters()))
    print(report)
    save(out,'roles',report)
    require(sum(x==y for x,y in zip(found,desired))>=6 and report['relation']>=9 and refs==[1,2])

if __name__=='__main__':
    train(output())
