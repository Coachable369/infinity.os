"""Read-only target feasibility on the frozen empirical scale, separate from release gates."""
from statistics import NormalDist
from math import isfinite
from human import rank
from matched import panel
from qa14_base import output,save


# ------------------------=
# FUNC: resolution
# DESC: Enumerate attainable finite ranks without assigning scores above the observed maximum.
# ------------------=
def resolution(hist,maximum,target=165):
    if not isfinite(target) or not hist or maximum<max(hist):
        raise ValueError('invalid reference or target')
    best=rank(hist,max(hist),maximum)
    tail=[rank(hist,k,maximum) for k in range(max(hist)-3,maximum+1)]
    p=NormalDist(100,15).cdf(target)
    return dict(target=target,percentile=100*p,cohort=sum(hist.values()),upper_tail=tail,
                highest_finite=best['norm_score'],resolvable=0<p<1 and
                (best['below']+best['tied']/2)/best['n']>=p)


if __name__=='__main__':
    tasks,norms=panel()
    report=resolution(norms['total'],sum(t.maximum for t in tasks if t.section in ('V','R','M')))
    save(output(),'resolution',report)
    print(report)
