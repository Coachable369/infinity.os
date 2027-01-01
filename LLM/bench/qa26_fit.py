"""CPU-only development fit. Single predicate spans, no question templates, choices or test data."""
import json
import random
import time
import shutil
import numpy as np
from qa19_train import CURRICULUM
from qa14_base import output,save,digest,require,ROOT
from amhr_binding import terms

# Independent lexical supervision. Each value labels an isolated directed argument pair.
LEXICON={
    'larger':'biggest|larger than|bigger|greater in size than|larger|larger in size|bulkier than',
    '-larger':'smaller|smaller than|tinier than|less in size than|more compact than',
    'above':'higher|higher than|taller|overtops|exceeds in height|exceeds the height of',
    '-above':'shorter|shorter than|lower|lower than|is beneath',
    'before':'first|earliest|earlier|prior to|arrived earlier|finished earlier|precede',
    '-before':'last|latest|later|later than|ends after|finishes after|follow',
    'faster':'fastest|move faster|outpace|faster than|moves more quickly than',
    '-faster':'slowest|moves more slowly than|slower than',
    'heavier':'heaviest|more massive|weigh more|weighs more than|outweigh',
    '-heavier':'lightest|weigh less|less massive|lighter',
    'owns':'has|own|holds title to|holds the deed for',
    'supports':'support|carry|carry around|transports|transport|conveys|moves by truck',
    '-supports':'carried by|transported by|moved by|borne by',
    'feeds':'power|supply|supplies|provides energy for',
    'causes':'causes|cause|prompts|provokes|brings about',
    'connects':'leads directly to|points to|links to|connects to|routes to|sends to',
    '-connects':'linked from|receives a link from|is pointed to by',
    'knows':'knows|met|visited|visits|meets|encountered',
    'inside':'sits inside|is in|lies within|inside of',
    'get':'gains|gained|gets|got|acquires|collects|receives|earned|found|picks up|wins|buys|adds',
    'lose':'loses|lost|gave away|hands out|donates|gives away|sells|drops|spends|removes|uses up|subtracts',
    'stock':'began with|starts with|initially has|has|had|owns|begins with|possesses|holds',
    'unknown':'possibly|would|purportedly|seems like|saw|reported|passed by|pretended to be|might be|not always',
}

# ------------------------=
# FUNC: examples
# DESC: Apply auxiliary and aspect variation to independent lexical observations.
# ------------------=
def examples():
    data={}
    for label,phrases in [*CURRICULUM.items(),*LEXICON.items()]:
        for p in phrases.split('|'):
            if p:
                data.setdefault(p,set()).add(label)
    # A quantity-bearing argument identifies the inventory sense of possession.
    for phrase,labels in sorted(data.items()):
        for label in sorted(labels):
            domain='count' if label in ('stock','get','lose') else 'entity'
            for aux in ('','is ','was ','has ','is now ','currently ','still ','really ','clearly ','slightly ','remains ','much '):
                yield domain,aux+phrase,label

# ------------------------=
# FUNC: fit
# DESC: Learn separate sparse softmax heads and emit a versioned, deterministic data-only adapter.
# ------------------=
def fit(out):
    require(shutil.disk_usage(ROOT).free>536870912)
    start=time.process_time()
    rng=random.Random(38051)
    data={}
    count=0
    for domain in ('entity','count'):
        rows=[(s,k) for tag,s,k in examples() if tag==domain]
        labels=sorted({k for s,k in rows})
        keys=sorted({key for s,k in rows for key in terms(s)})
        ids=dict(zip(keys,range(len(keys))))
        records=[]
        for s,k in rows:
            features=terms(s)
            if features:
                records.append(([ids[x] for x in features],np.array(list(features.values())),labels.index(k)))
        w=np.zeros((len(keys),len(labels)))
        for epoch in range(15):
            rng.shuffle(records)
            for indices,x,y in records:
                z=x@w[indices]
                p=np.exp(z-z.max())
                p/=p.sum()
                p[y]-=1
                w[indices]-=(.74/(1+epoch*.08))*x[:,None]*p[None,:]
        data[domain]=dict(labels=labels,weights={key:[[i,round(float(v),4)] for i,v in enumerate(row) if abs(v)>=.07] for key,row in zip(keys,w)})
        count+=len(records)
    save(out,'semantics',dict(version=1,heads=data))
    path=out/'semantics.json'
    print(dict(cpu=time.process_time()-start,rows=count,coefficients=sum(len(v) for a in data.values() for v in a['weights'].values()),
               size=path.stat().st_size,pin=digest(path)))

if __name__=='__main__':
    fit(output())
