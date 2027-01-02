"""Fit a bounded, class-balanced sentence readout without evaluation dependencies."""
from qa14_base import output,save,digest,require
from language12 import table,normalized,FILES
from sentence_inference import WIDTH,features
import time
import random
import math

import numpy as np


# ------------------------=
# FUNC: examples
# DESC: Stream examples in reproducible batches and balance entailment against both negative classes.
# ------------------=
def examples(limit,blocked,seen,unique=False):
    rng=random.Random(831607)
    counts=[0,0,0]
    for batch in table('snli-train').to_batches(max_chunksize=4096):
        rows=batch.to_pylist()
        rng.shuffle(rows)
        for row in rows:
            y=row['label']
            if y<0 or counts[y]>=limit//(2 if y==0 else 4):
                continue
            key=normalized(row['premise'])
            if not key or key in blocked or (unique and key in seen):
                continue
            ids=features(row['premise'],row['hypothesis'])
            if ids:
                seen.add(key)
                counts[y]+=1
                yield ids,int(y==0)
        if sum(counts)==limit:
            break
    require(sum(counts)==limit)


# ------------------------=
# FUNC: train
# DESC: Use disjoint subsets of training for parameter updates and calibration.
# ------------------=
def train(out):
    start=time.process_time()
    blocked=set()
    for split in ('snli-validation','rte','piqa','ecare-validation','copa'):
        field='goal' if split=='piqa' else 'premise'
        blocked.update(map(normalized,table(split)[field].to_pylist()))
    fit,calibration=set(),set()
    w=np.zeros(WIDTH,dtype=np.float64)
    acc=np.ones_like(w)
    # Quotas fill at different times. Shuffle compact indices across the entire
    # selected set to avoid a final run of updates from just one class.
    rows=[(np.asarray(ids,dtype=np.int32),y) for ids,y in examples(120000,blocked,fit)]
    before=sum(y for _,y in rows[-4096:])
    random.Random(349729).shuffle(rows)
    after=sum(y for _,y in rows[-4096:])
    require(sum(y for _,y in rows)==60000 and 1800<after<2300)
    for ix,y in rows:
        z=float(w[ix].sum())
        g=y-1/(1+math.exp(-max(-30.,min(30.,z))))
        acc[ix]+=g*g
        w[ix]+=.18*g/np.sqrt(acc[ix])
    w=w.astype('<f4')
    validation=[(float(w[ix].sum()),y) for ix,y in examples(4000,blocked|fit,calibration,True)]
    require(len(calibration)==4000 and fit.isdisjoint(calibration) and blocked.isdisjoint(fit|calibration))
    z,y=np.array(validation).T
    temps=np.arange(.5,3.01,.05)
    loss=[np.mean(np.logaddexp(0,z/t)-y*z/t) for t in temps]
    t=float(temps[np.argmin(loss)])
    prob=1/(1+np.exp(-z/t))
    path=out/'language.bin'
    with path.open('xb') as stream:
        stream.write(np.append(w,t).astype('<f4').tobytes())
    report=dict(train=120000,last4096_positive=[before,after],validation=len(y),temperature=t,bytes=path.stat().st_size,
                pin=digest(path),cpu=time.process_time()-start,active=int(np.count_nonzero(w)),
                accuracy=float(np.mean((z>0)==y)),brier=float(np.mean((prob-y)**2)),
                fit_premises=len(fit),calibration_source='snli-train',blocked=len(blocked),
                sources={k:v for k,v in FILES.items() if k!='ecare-train'})
    save(out,'fit',report)
    print(report,flush=True)


if __name__=='__main__':
    train(output())
