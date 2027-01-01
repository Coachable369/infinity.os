"""Independent phrase curriculum. No confirmation prompts, tracelogs, labels or templates."""
import random,resource,shutil,time
from qa18_fit import DATA
from qa14_base import ROOT,require,output,save,digest
from ali_binding import *

EXTRA={
 'faster':'faster|quicker|outpaces|runs faster|more rapidly|exceeds in speed|travels faster|more swiftly|quicker than',
 '-faster':'slower|less quickly|lags behind|travels slower|moves slower|less rapidly|slower than|outpaced by',
 'heavier':'weighs more|has more mass|exceeds the mass of|outweighs',
 '-heavier':'lighter than|smaller mass than|weighs less than',
 'left':'to the west|west of|left of', '-left':'to the east|east of|right of',
 'before':'earlier than|comes ahead|happens first before|starts before|preceded|is followed by',
 '-before':'later than|afterwards following|followed|preceded by|came after',
 'inside':'enclosed by|surrounded by|contained in|within|part of the contents of',
 '-inside':'held|contains within|holds|encompasses|embraces|wraps|encloses',
 'feeds':'supplies|gives energy to|sends current to|feeds|power source of|upstream of',
 '-feeds':'runs on power from|received power from|obtains energy from|fed by|dependent on power from',
 'causes':'triggered|caused|started|activated|induced|results in|produced|initiated',
 '-causes':'brought on by|caused by|follows as a result of|produced by',
 'unknown':'rode alongside|speculates about|talked with|watched|looked up|knows of|suspects|is close to|saw|with|by|nearby|implies nothing about',
 'association':'accompanies|varies with|covaries with|co-occurs with|corresponds with|seen alongside'}
CURRICULUM={**DATA}
for k,v in EXTRA.items():
    CURRICULUM[k]=(CURRICULUM.get(k,'')+'|'+v).strip('|')
DEV=[('noticeably faster than','faster'),('went a bit slower than','-faster'),('barely heavier than','heavier'),
     ('recently caused by','-causes'),('actually generated','causes'),('is currently powered by','-feeds'),
     ('fairly high above','above'),('is now lower than','-above'),('recently opened','opened'),
     ('arrived before','before'),('departed after','-before'),('fed directly by','-feeds')]

# ------------------------=
# FUNC: examples
# DESC: Build syntax augmentation shared across role classes, keeping negation in the graph.
# ------------------=
def examples():
    for k,terms in CURRICULUM.items():
        for span in terms.split('|'):
            base=span.split()
            for prefix in ('','just','once','nearly','still','well','clearly','frequently'):
                yield (prefix+' '+span).strip(),k
            if len(base)>1:
                yield ' '.join([base[0],'directly',*base[1:]]),k
            if base[0].endswith('s') and len(base[0])>4 and base[0] not in CLOSED:
                yield ' '.join([base[0][:-1],*base[1:]]),k

# ------------------------=
# FUNC: train
# DESC: Fit a directed multiclass log-linear head by minibatch gradient descent on sparse features.
# ------------------=
def train(out,seed,mode):
    start=time.process_time()
    rng=random.Random(seed)
    labels=sorted(CURRICULUM)
    rows=list(examples())
    support=sorted({form for s,_ in rows for w in s.split() for form in variants(w)})
    data=[(*features(s,mode),labels.index(k)) for s,k in rows]
    table=np.zeros((DIM,len(labels)),dtype='f')
    for epoch in range(12):
        rng.shuffle(data)
        for ids,v,y in data:
            z=v@table[ids]
            p=np.exp(z-z.max())
            p/=p.sum()
            p[y]-=1
            table[ids]-=(.84/(1+epoch*.09))*v[:,None]*p[None,:]
    name=f'{mode}-{seed}'
    save(out,name,dict(labels=labels,mode=mode,support=support,weights=table.astype('<f4').tobytes().hex()))
    path=out/(name+'.json')
    model=read_model(path,digest(path))
    correct=sum(bool(r:=model.rank(s)) and r[0][0]==k for s,k in DEV)
    return dict(cpu=time.process_time()-start,pin=digest(path),dev=correct,n=len(rows),size=path.stat().st_size,
                parameters=table.size,nonzero=int(np.count_nonzero(table)))

if __name__=='__main__':
    out=output()
    require(shutil.disk_usage(ROOT).free>800*1024**2)
    report={f'{m}-{s}':train(out,s,m) for m in ('all','word','char') for s in ([723,791,913] if m=='all' else [723])}
    save(out,'training',dict(models=report,rss=resource.getrusage(0).ru_maxrss))
    print(report)
    require(all(r['dev']>=9 for n,r in report.items() if n.startswith('all-')))
