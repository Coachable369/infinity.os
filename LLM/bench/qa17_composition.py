"""Train a small count-based relation bridge from independent two-hop observations."""
import time
import random
from qa14_base import output,save,require,digest,resource
from ard_model import Composition

# ------------------------=
# FUNC: samples
# DESC: Observe endpoints in small synthetic worlds. Withhold longer paths and all sealed domains.
# ------------------=
def samples():
    rng = random.Random(81704)
    for _ in range(96):
        # Independent coordinates for mass, time, location, intervals and ancestry.
        worlds = {k:rng.sample(range(80),3) for k in ('heavier','above','before','left','inside','parent','feeds')}
        # Correlation and direct intervention have no assumed closure. Sample their edges separately.
        pairs = {}
        for k,values in worlds.items():
            pairs[k] = (values[0]<values[1],values[1]<values[2],values[0]<values[2])
        for k in ('causes','association'):
            pairs[k] = tuple(rng.random()<.3 for _ in range(3))
        for a,first in pairs.items():
            for b,second in pairs.items():
                if first[0] and second[1]:
                    yield a,b,a if first[2] else None


# ------------------------=
# FUNC: fit
# DESC: Derive endpoint labels from observed ordered triples and reject mixed or unverified evidence.
# ------------------=
def fit():
    return Composition(samples())


if __name__=='__main__':
    start = time.process_time()
    out = output()
    c = fit()
    checks = [(a,a,c.compose(a,a)==a) for a in ('heavier','before','inside')]
    require(all(row[-1] for row in checks) and c.compose('association','causes') is None)
    path = out/'bridge.bin'
    path.write_bytes(c.counts.tobytes())
    stats = dict(pin=digest(path),cpu=time.process_time()-start,parameters=c.counts.size,bytes=path.stat().st_size)
    save(out,'bridge',stats)
    print(stats)
