"""Independent development curriculum. Labels come from directed fact templates, before rendering."""
import random,time,shutil
from qa19_train import CURRICULUM
from qa14_base import ROOT,output,save,require,digest
from aca_graph import Branches,Language
from nsg import models
from aca_policy import vector,predict,Policy,np

# ------------------------=
# FUNC: development
# DESC: Render inverse roles and deliberately unrelated questions without any held-out assessments.
# ------------------=
def development():
    rng=random.Random(14182)
    for label,spans in sorted(CURRICULUM.items()):
        kind=label.lstrip('-')
        if kind in ('property','like','unknown','association'):
            continue
        for i,s in enumerate(spans.split('|')):
            for j in range(3):
                a,b=rng.sample('Moss Brin Saul Nico Jin Oona Uri'.split(),2)
                x,y=(b,a) if label.startswith('-') else (a,b)
                target=kind if j<2 else ('before' if kind!='before' else 'inside')
                question=rng.choice(CURRICULUM[target].split('|'))
                u,v=(y,x) if j==1 else (x,y)
                text=f'{a} {s} {b}. Is there evidence that {u} {question} {v}?'
                yield i%4==0,text,(x.lower(),kind,y.lower()),(u.lower(),target,v.lower())

# ------------------------=
# FUNC: train
# DESC: Fit graph correctness on training predicates and calibrate on separate predicate variants.
# ------------------=
def train(out):
    require(shutil.disk_usage(ROOT).free>800*1024**2)
    start=time.process_time()
    pair=models()
    engines=Branches(Language(pair),pair)
    train,valid=[],[]
    for held,q,fact,goal in development():
        pool=engines.candidates(q)
        for c in pool:
            sc=c.discourse.scene
            k=sc.query
            matches=k and (k.source,k.kind,k.target)==goal
            valid_graph=c.viable and matches and any((e.source,e.kind,e.target)==fact for e in sc.edges)
            (valid if held else train).append((vector(c,pool),int(bool(valid_graph))))
    x,y=map(np.asarray,zip(*train))
    w=np.zeros(x.shape[1])
    for _ in range(450):
        w-=.65*(x.T@(predict(w,x)-y)/len(y)+.001*w)
    z,h=map(np.asarray,zip(*valid))
    pred=predict(w,z)
    # Pool adjacent violators for a nondecreasing calibration curve with smoothed empty bins.
    blocks=[]
    for i in range(10):
        sample=h[(pred*10).astype(int)==i]
        blocks.append((1,sum(map(int,sample))+.1+i*.2,len(sample)+2))
        while len(blocks)>1 and blocks[-1][1]/blocks[-1][2]<blocks[-2][1]/blocks[-2][2]:
            a,b=blocks.pop(),blocks.pop()
            blocks.append(tuple(x+y for x,y in zip(a,b)))
    curve=[s/n for count,s,n in blocks for _ in range(count)]
    save(out,'policy',dict(weights=w.tolist(),curve=curve))
    path=out/'policy.json'
    fit=Policy(path,digest(path))
    report=dict(train=len(y),calibration=len(h),positive=int(h.sum()),cpu=time.process_time()-start,
                bytes=path.stat().st_size,pin=digest(path),brier=float(np.mean((pred-h)**2)),
                calibrated=float(np.mean((np.interp(pred,np.arange(10)/10+.05,fit.curve)-h)**2)))
    save(out,'fit',report)
    print(report)
    require(len(h)>100 and 0<h.sum()<len(h) and report['calibrated']<.25)

if __name__=='__main__':
    train(output())
