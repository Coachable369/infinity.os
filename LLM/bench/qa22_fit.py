"""Disjoint development only. No historical items, family generators or answer keys imported."""
import random,time,shutil
from collections import defaultdict
from qa14_base import output,save,ROOT,require,digest
from amhr_refine import context,initial,compute,verify
from amhr_graph import compile_plan

# ------------------------=
# FUNC: curriculum
# DESC: Derive expected values by construction from alternate vocabulary and operator distributions.
# ------------------=
def curriculum(seed,n=80):
    rng=random.Random(seed)
    for i in range(n):
        a,b,c,d=rng.sample('hue sumac jon ibex opal dune rhea alma jade indigo iris'.split(),4)
        x,y=rng.sample(range(-75,-20),2)
        z=rng.randrange(1,9)
        bits=''.join(rng.choices('01',k=13))
        parity=sum(m==n for m,n in zip(bits,bits[1:]))%2
        yield f'{a} above {b}. {b} above {c}. Is {a} above {c}?',True
        yield f'{b} after {a}. {c} after {b}. List the sequence?',(a,b,c)
        yield f'{b} before {a}. {a} before {b}. Who comes first?',None
        yield f'{a} above {b}. {c} above {b}. Who is highest?',None
        yield f'{b} before {c}. {a} after {c}. Who is earliest?',b
        yield f'{b} implies {a}. {c} is a {b}. Is {c} a {a}?',True
        yield f'Each {a} is a {b}. {c} is not a {b}. Is {c} a {a}?',False
        yield f'{b} implies {a}. {c} is a {a}. Is {c} a {b}?',None
        yield f'{a} points to {c}. {b} points to {d}. What vertex matches {a}?',b
        yield f'Start at ({x},{y}). Turn right 270 degrees. Give the coordinates?',(-y,x)
        yield f'Start at ({x},{y}). Mirror in y axis. Mirror in x axis. Give the coordinates?',(-x,-y)
        yield f'A machine maps w to w plus {z}. Apply it once to {x}. Find the output?',x+z
        yield f'A machine maps w to w plus {z}. Apply it {z+3} times to {x}. Find the output?',x+(z+3)*z
        yield f'Light is off. Switch at every matching pair in {bits}. What is its state?',('off','on')[parity]
        yield f'Light is off. Switch at every change in {bits}. What is its state?',('off','on')[int(bits[0]!=bits[-1])]

# ------------------------=
# FUNC: fit
# DESC: Estimate local correctness, incremental recovery and conditional verification reliability with smoothing.
# ------------------=
def fit():
    out=output()
    require(shutil.disk_usage(ROOT).free>800*1024**2)
    st=time.process_time()
    groups=defaultdict(lambda:[0,0,0,0,0])
    distinct=set()
    for q,y in curriculum(7704):
        p=compile_plan(q)
        require(p is not None)
        if q in distinct:
            continue
        distinct.add(q)
        a=initial(p)
        b=compute(p)
        attempted=verify(p,b)
        good=a.value is not None and a.value==y
        correct=attempted and b.value==y
        for key in ('global',' '.join(context(p,a))):
            for i,x in enumerate((1,good,correct-good,int(attempted),correct)):
                groups[key][i]+=int(x)
    table={k:[(a+1)/(n+2),(max(0,d)+1)/(n+2),(b+1)/(m+2)] for k,(n,a,d,m,b) in groups.items()}
    save(out,'table',table)
    validation=[]
    for q,y in curriculum(98445,30):
        if q in distinct:
            continue
        p=compile_plan(q)
        a=initial(p)
        b=compute(p)
        pre,gain,post=table.get(' '.join(context(p,a)),table['global'])
        validation.append([pre,int(a.value is not None and a.value==y),post,int(b.value is not None and b.value==y),verify(p,b)])
    raw=out/'table.json'
    info=dict(rows=len(distinct),holdout=len(validation),parameters=len(table)*3,cpu=time.process_time()-st,
              brier=sum((p-y)**2 for p,y,*_ in validation)/len(validation),
              bytes=raw.stat().st_size,sha=digest(raw))
    save(out,'validation',validation)
    save(out,'training',info)
    print(info)
    require(len(distinct)>600 and len(validation)>200 and all(0<p<1 for row in table.values() for p in row))

if __name__=='__main__':
    fit()
