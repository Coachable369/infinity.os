"""Train a signed predicate classifier only on existing development material."""
from qa19_train import CURRICULUM,DEV
from qa14_base import ROOT,output,save,require,digest
from amhr_binding import terms,Verifier
import random,numpy as np,shutil,time

# ------------------------=
# FUNC: fit
# DESC: Estimate sparse role projections and validate direction on disjoint modifier permutations.
# ------------------=
def fit(out):
    require(shutil.disk_usage(ROOT).free>800*1024**2)
    start=time.process_time()
    rng=random.Random(711043)
    forms={s:k for k,p in CURRICULUM.items() for s in p.split('|') if s}
    classes=sorted(set(forms.values()))
    training=[]
    validation=[]
    for phrase,label in sorted(forms.items()):
        for prefix in ('','was','is','has','really','initially','had','is now','was once','were'):
            training.append(((prefix+' '+phrase).strip(),label))
        validation.append(('reportedly still '+phrase,label))
    features=sorted({f for s,k in training for f in terms(s)})
    ids={f:j for j,f in enumerate(features)}
    dataset=[(np.asarray([ids[f] for f in terms(s)],dtype=int),np.array(list(terms(s).values())),classes.index(k)) for s,k in training]
    w=np.zeros((len(features),len(classes)))
    for epoch in range(13):
        rng.shuffle(dataset)
        for indices,v,y in dataset:
            z=v@w[indices]
            p=np.exp(z-z.max())
            p/=p.sum()
            p[y]-=1
            w[indices]-=(.64/(1+epoch*.06))*v[:,None]*p[None,:]
    weights={key:{k:round(float(value),4) for k,value in zip(classes,row) if abs(value)>.045}
             for key,row in zip(features,w)}
    blob=dict(weights=weights,lexicon=classes,curve=[.5]*10,forms=forms)
    save(out,'uncalibrated',blob)
    path=out/'uncalibrated.json'
    model=Verifier(path,digest(path))
    bins=[[1,2] for _ in range(10)]
    for s,k in validation:
        if guesses:=model.rank(s):
            label,p=guesses[0]
            a=bins[int(10*p)]
            a[0]+=int(label==k)
            a[1]+=1
    blob['curve']=[a/b for a,b in bins]
    save(out,'binding',blob)
    path=out/'binding.json'
    v=Verifier(path,digest(path))
    good=sum(bool(g:=v.rank(s)) and g[0][0]==k for s,k in DEV)
    meta=dict(cpu=time.process_time()-start,bytes=path.stat().st_size,pin=digest(path),rows=len(training),
              calibration=len(validation),bins=bins,parameters=sum(map(len,weights.values())),correct=good,dev=len(DEV))
    save(out,'fit',meta)
    print(meta)
    require(good>=9)

if __name__=='__main__':
    fit(output())
