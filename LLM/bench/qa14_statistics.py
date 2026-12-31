"""Paired effects, family-wise tests and data for independent replication. No release-write access."""
import math
import hashlib
from collections import Counter
import numpy as np
from qa14_base import ROOT,read,save,output,require,identities,sys


# ------------------------=
# FUNC: wilson
# DESC: Calculate a descriptive Wilson interval including abstentions in n.
# ------------------=
def wilson(k,n):
    z = 1.95996398454
    p = k/n
    h = z*math.sqrt(p*(1-p)/n+(z/2/n)**2)
    return [round((p+z*z/2/n+d*h)/(1+z*z/n)*100,3) for d in (-1,1)]


# ------------------------=
# FUNC: delta
# DESC: Resample paired observations or whole cue blocks and report two-sided exact discordance.
# ------------------=
def delta(left,right,chunk=1):
    diff = np.subtract(left,right).reshape(-1,chunk).mean(axis=1)
    gen = np.random.default_rng(366213)
    boot = np.concatenate([gen.choice(diff,(200,len(diff))).mean(axis=1) for _ in range(50)])
    wins = int(np.sum(diff>0))
    losses = int(np.sum(diff<0))
    n = wins+losses
    p = min(1.,(2*sum(math.comb(n,i) for i in range(min(wins,losses)+1)))/(1<<n))
    return dict(pp=round(100*diff.mean(),4),interval=(100*np.quantile(boot,[.025,.975])).round(4).tolist(),
                wins=wins,losses=losses,p=p,blocks=len(diff))


# ------------------------=
# FUNC: holm
# DESC: Adjust all tested contrasts in one named family and keep the raw p values too.
# ------------------=
def holm(contrasts):
    floor = 0.
    for i,r in enumerate(sorted(contrasts.values(),key=lambda x:x['p'])):
        floor = min(1.,max(floor,r['p']*(len(contrasts)-i)))
        r['holm'] = floor
    return contrasts


# ------------------------=
# FUNC: curve
# DESC: Count exact task successes and profile actual consumed compute instead of just ceiling budgets.
# ------------------=
def curve(path):
    rows = {}
    for n in [0,10,100,1000,10000]:
        result = read(path/f'stage{n}.json')
        arms = {}
        for k,items in result['stats'].items():
            x = np.array([v[:-1] for v in items])
            hits = result['hits'][k]
            require(len(items)==len(hits)==128 and sum(hits)==result['total'][k])
            arms[k] = dict(correct=sum(hits),wilson=wilson(sum(hits),128),
                           group=[sum(hits[j::4]) for j in range(4)],cpu=x[:,1].sum()/1000,
                           efficiency=sum(hits)*1000/x[:,1].sum(),median=float(np.median(x[:,0])),
                           p95=float(np.quantile(x[:,0],.95)),means=x.mean(axis=0).tolist(),
                           maxima=x.max(axis=0).tolist(),stops=dict(Counter(v[-1] for v in items)))
        contrasts = holm({k:delta(result['hits']['full'],h,4) for k,h in result['hits'].items() if k!='full'})
        rows[str(n)] = dict(arms=arms,contrasts=contrasts,**{k:result[k] for k in
                          ('disk','training','records','replays','rss','paired','audit')})
    return rows


# ------------------------=
# FUNC: battery
# DESC: Verify locks and calculate aggregate and paired faculty outcomes from every stored prediction.
# ------------------=
def battery(native,reader,hermes):
    spec = read(native/'lock.json')
    require(read(reader/'lock.json')==spec==read(hermes/'lock.json'))
    release = read(reader/'release.json')
    groups = np.array(spec['groups'])
    raw = {}
    for folder,names in [(native,read()['versions']),(reader,['ACF','DAM','CPP','release']),(hermes,['Hermes'])]:
        for name in names:
            record = read(folder/(name+'.json'))
            hits = record['hits']
            require(len(hits)==len(groups) and len(record['margins'])==spec['size'])
            counts = {}
            for g,(correct,n,answer) in record['scores'].items():
                subset = np.array(hits)[groups==g].tolist()
                require(sum(subset)==correct and len(subset)==n)
                counts[g] = dict(correct=correct,n=n,attempted=answer,ci=wilson(correct,n))
            recall = [read(p) for p in sorted(folder.glob(name+'-recall*.json'))]
            if folder!=reader:
                require(len(recall)==4)
            speed = [v/1e6 for t in recall for v in np.diff([0]+t['speed']['elapsed_ns']).tolist()]
            raw[name] = dict(correct=sum(hits),n=len(hits),index=record['human']['scores']['total'],
                       faculty=counts,recall=dict(sum((Counter(t['metrics']) for t in recall),Counter())),
                       cpu=record['cpu'],elapsed=record['elapsed'],rss=record['rss'],
                       speed=np.quantile(speed,[.5,.95]).tolist() if speed else None,
                       changed=sum(a!=b for a,b in zip(record['margins'],release['margins'],strict=True)),
                       decision_changes=sum(int(np.sign(a)!=np.sign(b)) for a,b in zip(record['margins'],release['margins'],strict=True)))
            if name in ('0.11.0','ACF','Hermes'):
                comparison = {}
                for k in [*sorted(set(groups.tolist())),'hard','fresh','all']:
                    select = (np.ones(len(groups),bool) if k=='all' else
                              np.char.startswith(groups,k+'/') if k in ('hard','fresh') else groups==k)
                    subset = lambda v:np.array(v)[select].tolist()
                    comparison[k] = delta(subset(release['hits']),subset(hits))
                raw[name]['release_minus'] = holm(comparison)
    return raw


# ------------------------=
# FUNC: report
# DESC: Refuse mismatched artifacts and retain an independent digest of every raw result.
# ------------------=
def report(arch,path,native,reader,hermes):
    out = output()
    before = read(arch/'architecture.json')['identities']
    after = identities()
    require(before==after)
    data = dict(curve=curve(path),benchmark=battery(native,reader,hermes),pins=before)
    for folder in (arch,path,native,reader,hermes):
        data[folder.name] = {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in folder.glob('*.json')}
    save(out,'summary',data)
    print(out,flush=True)


if __name__=='__main__':
    report(*(ROOT/'runs'/identifier for identifier in sys.argv[1:]))
