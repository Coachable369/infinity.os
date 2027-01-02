"""Independent low-rank CPU mappings. Never equate activation and word spaces."""
import json
import re
import numpy as np

from versions import ROOT,read,semver
from .native import MODEL,digest,unit,concepts,sources

SHAPES = {'representation':128,'analogy':200,'causal':200}
PINS = ROOT/'bench/results/acf/bridges.json'

# ------------------------=
# FUNC: examples
# DESC: Learn from training premises only, excluding all validation stimuli and repeated premises.
# ------------------=
def examples(native,kind):
    if kind=='representation':
        for title,body,example in sources():
            for text in (title,body,example):
                state = native.encode(text)
                if state is not None:
                    yield unit(native.apply(native.route(state),state)),native.semantic(text)
    elif kind=='analogy':
        for title,body,example in sources():
            yield native.semantic(title+' '+body),native.semantic(example)
    elif kind=='causal':
        import pyarrow.parquet as pq
        seen = set()
        files = read(ROOT/'bench/results/context12/fit.json')['files']
        for name in ('ecare-validation','snli-validation','rte','piqa','copa','ecare-train'):
            path = ROOT.parent/'build/ariaes'/(name+'.parquet')
            if digest(path)!=files[name]:
                raise ValueError('dataset drift')
            for r in pq.read_table(path).to_pylist():
                p = r.get('premise',r.get('goal'))
                key = ' '.join(re.findall(r'\w+',p.casefold()))
                if key in seen:
                    continue
                seen.add(key)
                if name!='ecare-train':
                    continue
                a,b = (native.semantic(r[k]) for k in ('choice1','choice2'))
                x,y = native.semantic(p),(a-b)*(1-2*r['label'])
                yield (x,y) if r['question']=='effect' else (y,x)
    else:
        raise ValueError('unknown bridge')

# ------------------------=
# FUNC: fit
# DESC: Select a factorization on a deterministic source split with a small multiply-count penalty.
# ------------------=
def fit(native,kind,folder,version):
    semver(version)
    x,y = map(np.stack,zip(*examples(native,kind)))
    held = np.arange(len(x))%5==0
    a,b = x[~held],y[~held]
    matrix = np.linalg.solve(a.T@a+np.eye(x.shape[1])*1.,a.T@b)
    u,s,v = np.linalg.svd(matrix,full_matrices=False)
    trials = {}
    choices = {}
    for rank in (8,24,48):
        left,right = (u[:,:rank]*s[:rank]).astype('<f4'),v[:rank].astype('<f4')
        choices[str(rank)] = left,right
    sparse = matrix.copy()
    sparse[np.abs(sparse)<np.quantile(np.abs(sparse),.9)] = 0
    for label,m in [('dense',matrix),('sparse',sparse),*[(k,l@r) for k,(l,r) in choices.items()]]:
        z = x[held]@m
        target = y[held]
        cosine = ((z*target).sum(1)/np.maximum(1e-8,np.linalg.norm(z,axis=1)*np.linalg.norm(target,axis=1)))
        cost = sum(t.size for t in choices[label]) if label in choices else np.count_nonzero(m)
        trials[label] = dict(cosine=float(cosine.mean()),coefficients=int(cost))
    selected = max(choices,key=lambda k:trials[k]['cosine']-.0000003*trials[k]['coefficients'])
    path = folder/(kind+'.bin')
    with path.open('xb') as file:
        for t in choices[selected]:
            file.write(t.tobytes())
    return dict(kind=kind,version=version,build=folder.name,model=MODEL['model'],bank=MODEL['bank'],
                sha256=digest(path),rank=int(selected),training=len(a),development=int(held.sum()),
                trials=trials,device='cpu',neural_updates=1,association_updates=0,memory_updates=0)

class Bridges:
    # ------------------------=
    # FUNC: __init__
    # DESC: Validate every individual artifact against its pinned checkpoint, length, digest and value range.
    # ------------------=
    def __init__(self,pins=PINS):
        self.weights = {}
        records = read(pins)
        if pins==PINS and set(records)!=set(SHAPES):
            raise ValueError('missing bridge')
        for name,m in records.items():
            semver(m['version'])
            width,rank = SHAPES[name],m['rank']
            if (name!=m['kind'] or rank not in (8,24,48) or m['model']!=MODEL['model']
                    or m['bank']!=MODEL['bank'] or not re.fullmatch(r'[0-9]+T[0-9]+Z-[0-9]+',m['build'])):
                raise ValueError('incompatible bridge')
            path = (PINS.parent/'weights'/(name+'.bin') if pins==PINS else
                    ROOT/'runs'/m['build']/(name+'.bin'))
            if path.stat().st_size!=(width+200)*rank*4 or digest(path)!=m['sha256']:
                raise ValueError('bridge corruption')
            raw = np.fromfile(path,'<f4')
            if not np.isfinite(raw).all():
                raise ValueError('nonfinite bridge')
            self.weights[name] = raw[:width*rank].reshape(width,rank),raw[width*rank:].reshape(rank,200)

    # ------------------------=
    # FUNC: project
    # DESC: Apply a learned map or its bilinear reverse for ranking causes against observed effects.
    # ------------------=
    def project(self,kind,x,meter,reverse=False):
        if meter.bridges>=meter.cap.bridges or not meter.allow(2048):
            return None
        a,b = self.weights[kind]
        if x.shape!=((200,) if reverse else (len(a),)) or not np.isfinite(x).all():
            raise ValueError('incompatible space')
        meter.bridges += 1
        return unit((x@b.T)@a.T if reverse else (x@a)@b)
