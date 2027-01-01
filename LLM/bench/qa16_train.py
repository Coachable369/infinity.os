"""Train a bounded metric and two small CPU readouts. No evaluation labels or model changes."""
import hashlib
import itertools
import random
import time
from zipfile import ZipFile
import numpy as np
from qa14_base import output,save,require,ROOT,read,digest,resource,canonical
from cag import Frame,DIM
from cag_model import Lexical,WORDNET,MODEL_FORMAT,PAIR,probability,structural_features


# ------------------------=
# FUNC: fit
# DESC: Fit regularized logistic contrasts with Newton steps on development examples only.
# ------------------=
def fit(data):
    x,y = map(np.array,zip(*data))
    w = np.zeros(x.shape[1])
    ridge = np.eye(len(w))*.3
    for _ in range(24):
        p = probability(x,w)
        step = np.linalg.solve((x.T*(p*(1-p)))@x+ridge,x.T@(p-y)+ridge@w)
        w -= step
        if np.linalg.norm(step)<1e-8:
            break
    require(np.isfinite(w).all())
    return w


# ------------------------=
# FUNC: pairs
# DESC: Contrast equivalence against peers, antonyms and distractors from a separate source vocabulary.
# ------------------=
def pairs(lex,excluded,rng):
    by_sense = {}
    for k,ids in lex.senses.items():
        for sid in ids:
            by_sense.setdefault(sid,[]).append(k)
    words = sorted(lex.senses)
    rng.shuffle(words)
    from retrieval import entry
    for k in words[:16000]:
        _,near,neg,hierarchy = lex.lookup(k)
        alternatives = {v for sid in lex.senses[k] for v in by_sense[sid]}-{k}
        targets = []
        for group in (near,neg,hierarchy):
            if group:
                targets.append(entry(rng.choice(group))[0].decode())
        if alternatives:
            targets.append(rng.choice(sorted(alternatives)))
        targets.append(rng.choice(words))
        for t in targets:
            if k!=t and tuple(sorted((k,t))) not in excluded:
                yield lex.features(k,t),int(t in alternatives)


# ------------------------=
# FUNC: contrasts
# DESC: Synthesize varied properties and deliberately misleading names. No evaluation equations are used.
# ------------------=
def contrasts(rng):
    expressions = ('2*u+v','u*u+v','(u+2)/v','min(u+1,v)','max(u-v,v)','u*u-v','u/(v+1)','u+v+4')
    for j in range(1200):
        a,b = rng.sample(expressions,2)
        label = 'item'+str(j)
        first = Frame(label,('round',),('device',),law=a,roles=('u','v'))
        for valid in (True,False,False):
            name = rng.choice([label,'peer'+str(j)])
            other = Frame(name,(rng.choice(['smooth','round']),),('device',) if j%2 else ('system',),
                          law=(a if valid else b).translate(str.maketrans('uv','rs')),roles=('r','s'))
            yield first,other,int(valid)


# ------------------------=
# FUNC: train
# DESC: Learn diagonal channel scales, calibrate a relation readout and report validation on unseen terms.
# ------------------=
def train(out):
    started,cpu = time.monotonic(),time.process_time()
    require(digest(next((ROOT/'runs').glob('*-46105/lock.json')))=='8d885ade894ce1317e1787e37dc98c89e64d322077bf962870fb5584eaf49770')
    # Read term identities solely for exclusion, never scores or categories.
    import csv
    from simverb import ARCHIVE,SOURCE_SHA,SOURCE,SHA
    require(digest(ARCHIVE)==SOURCE_SHA and digest(SOURCE)==SHA)
    with ZipFile(ARCHIVE) as z:
        excluded = {tuple(sorted(line.decode().split()[:2])) for line in z.open('data/SimVerb-3000-test.txt')}
    with SOURCE.open() as f:
        excluded.update(tuple(sorted((r['word1'],r['word2']))) for r in csv.DictReader(f,delimiter='\t'))
    lex = Lexical()
    rng = random.Random(343910)
    dataset = list(pairs(lex,excluded,rng))
    examples = list(contrasts(rng))
    x = np.stack([np.square(a.encode()-b.encode()) for a,b,_ in examples[:-600]])
    y = np.array([v for _,_,v in examples[:-600]])
    # Fisher-style contrast, pooled over planes to avoid learning hash bucket identities.
    gaps = (x[y==0].mean(0)-x[y==1].mean(0)).reshape(4,32).sum(1)
    metric = np.repeat(np.exp(np.clip(gaps,-1,1)),32)
    structure = [(structural_features(a,b,metric),y) for a,b,y in examples]
    report = {}
    model = dict(format=MODEL_FORMAT,source=WORDNET,pair=PAIR,metric=metric.tolist())
    for key,rows,n in [('lexical',dataset,4000),('structural',structure,600)]:
        w = fit(rows[:-n])
        features,labels = map(np.array,zip(*rows[-n:]))
        p = probability(features,w)
        correct = int(np.sum((p>.5)==labels))
        report[key] = dict(train=len(rows)-n,n=n,correct=correct,brier=float(np.square(p-labels).mean()))
        require(correct>.9*n and labels.sum()>0)
        model[key] = w.tolist()
    save(out,'model',model)
    report.update(seconds=time.monotonic()-started,cpu=time.process_time()-cpu,
                  rss=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,excluded=len(excluded),
                  pin=digest(out/'model.json'),bytes=(out/'model.json').stat().st_size)
    save(out,'fit',report)
    print(report)


if __name__=='__main__':
    train(output())
