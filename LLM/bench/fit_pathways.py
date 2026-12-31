"""Generate reproducible source tasks, counterfactual paths and bounded, authenticated CPU priors."""
import hashlib
import os
import random
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT))
from pathways import Problem,OPS,execute,train,Prior,canonical,FACULTIES

# Each row describes source data only. The policy sees composable cues, never a test identifier.
SOURCE = dict(deduction=('rules masks','union intersect invert'),induction=('series change','add double prefix'),
              math=('scale difference','double subtract difference'),spatial=('direction relative','reverse rotate reflect'),
              physical=('accumulate motion','prefix reflect double'),causal=('influence propagate','maximum minimum union'),
              analogy=('relative correspondence','reflect reverse add'),transfer=('change direction','rotate double subtract'),
              hypothesis=('observations predict','difference double rotate'),creative=('design constraints','reverse filter sort'),
              diagnosis=('observations error','difference filter maximum'),verification=('rules check','flip invert intersect'))


# ------------------------=
# FUNC: corpus
# DESC: Construct paired demonstrations, independent query outcomes and perturbed sequences on separate inputs.
# ------------------=
def corpus(seed=73181,n=160):
    rng = random.Random(seed)
    for domain,(cue,choices) in SOURCE.items():
        for i in range(n):
            depth = 2+i%2
            path = tuple(rng.sample(choices.split(),depth))
            xs = [tuple(rng.randint(-5,7) for _ in range(5)) for _ in range(4)]
            examples = tuple((x,execute(path,x)) for x in xs[:3])
            task = Problem(domain,tuple(cue.split()),examples,xs[-1],depth)
            alternatives = [path]
            for j in range(depth*2):
                k = j%depth
                alt = path[:k]+(rng.choice(OPS),)+path[k+1:]
                if alt not in alternatives:
                    alternatives.append(alt)
            alternatives.append(('reverse',))
            if any(any(execute(p,x)!=execute(path,x) for x in xs) for p in alternatives):
                yield task,alternatives,execute(path,xs[-1])


# ------------------------=
# FUNC: fit
# DESC: Validate a round trip, all faculty outcomes and an independent reversal before saving the new prior.
# ------------------=
def fit():
    start = time.process_time()
    model = train(corpus())
    data = canonical(model)
    pin = hashlib.sha256(data).hexdigest()
    prior = Prior(data,pin)
    if {tuple(row[:2]) for row in model['counts']}!={(f,s) for f in FACULTIES for s in (0,1)}:
        raise ValueError('untrained faculty')
    if prior.weight(('direction','relative'),'start','rotate')<=prior.weight(('direction','relative'),'start','invert'):
        raise ValueError('missing spatial preference')
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    (out/'cpp.json').write_bytes(data)
    print(out,pin,len(prior.weights),model['samples'],len(data),round(time.process_time()-start,3))

if __name__=='__main__':
    fit()
