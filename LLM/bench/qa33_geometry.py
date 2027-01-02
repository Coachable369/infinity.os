"""Generate answer-separated, balanced rotation controls without running Ariaes."""
import sys
import numpy as np
from qa14_base import output, save, digest
import itertools
from structure_train import solids

# ------------------------=
# FUNC: render
# DESC: Sample orthographic cube exteriors on a dense grid, with seams and oblique face lighting.
# ------------------=
def render(points,rng):
    axes,r=np.linalg.qr(rng.normal(size=(3,3)))
    axes*=np.sign(np.diag(r))
    axes[:,2]*=np.sign(np.linalg.det(axes))
    u,v,w=axes.T
    uv=points@axes[:,:2]
    half=.5*np.abs(axes[:,:2]).sum(0)
    low,high=uv.min(0)-half,uv.max(0)+half
    grid=(np.indices((72,72))[::-1].reshape(2,-1).T+.5)/72
    ray=(low+grid*(high-low))@axes[:,:2].T
    d=(points[None]-ray[:,None])/w
    a=d-.5/np.abs(w)
    b=d+.5/np.abs(w)
    t=np.where(a.max(2)<=b.min(2),a.max(2),np.inf)
    visible=np.isfinite(t.min(1))
    which=t.argmin(1)
    hit=ray[visible]+t.min(1)[visible,None]*w-points[which[visible]]
    seam=np.sort(np.abs(hit),axis=1)[:,1]>.44
    lum=np.zeros(len(ray))
    lum[visible]=(.5+.5*np.abs(w)[np.abs(hit).argmax(1)])*(1-.95*seam)
    vals=lum.reshape(12,6,12,6).mean((1,3))
    occ=visible.reshape(12,6,12,6).mean((1,3))>=.5
    levels=np.where(occ,np.searchsorted(np.quantile(vals[occ],[1/3,2/3]),vals)+1,0)
    return '/'.join(''.join('.xyz'[i] for i in row) for row in levels)

# ------------------------=
# FUNC: key
# DESC: Canonicalize exactly under translations and the 24 proper axis rotations.
# ------------------=
def key(pts):
    return min(tuple(sorted(map(tuple,q-q.min(0)))) for p in itertools.permutations(np.eye(3,dtype=int))
               for signs in itertools.product([-1,1],repeat=3) if np.linalg.det(m:=np.array(p)*signs)>0
               for q in [pts@m])

# ------------------------=
# FUNC: sample
# DESC: Draw pairs without querying any reader, excluding mirror-symmetric controls.
# ------------------=
def sample(seed):
    rng=np.random.default_rng(seed)
    groups=solids()
    rows=[]
    for i in range(128):
        while True:
            x=groups[int(rng.integers(len(groups)))]
            y=x if i%2==0 else x*[-1,1,1] if i%4==1 else groups[int(rng.integers(len(groups)))]
            if (key(x)==key(y))==(i%2==0):
                break
        q=f'Are these the same rotated block object? {render(x,rng)} vs {render(y,rng)}? A) Yes B) No. Answer A or B.'
        rows.append([q,int(i%2==0)])
    return rows


if __name__=='__main__':
    out=output()
    rows=sample(int(sys.argv[1]))
    save(out,'controls',rows)
    save(out,'inputs',[[q,0] for q,y in rows])
    print(digest(out/'inputs.json'),digest(out/'controls.json'))
