"""Post-freeze diagnostic on unseen branched solids with and without high-frequency surface noise."""
from archive_paths import run_file
import json
import os
import random
import secrets
import sys
import numpy as np
from depth import objects
from standard import ROOT, BIN, read, probe, pick, SUFFIX, seal, digest
from versions import paths
from spatial import project
from test_spatial import render

# ------------------------=
# FUNC: challenge
# DESC: Pair novel chiral solids with independent poses and matched mirror and unrelated distractors.
# ------------------=
def challenge(seed):
    rng=random.Random(seed)
    gen=np.random.default_rng(seed)
    used=set()
    left=[]
    right=[]
    for i in range(48):
        obj,mirror=objects(rng,used,13)
        left.append(rng.choice(obj))
        right.extend([rng.choice(obj),rng.choice(mirror if i%2 else objects(rng,used,13)[0])])
    a=project(np.array(left),gen).repeat(2,axis=0)
    b=project(np.array(right),gen)
    sheets={}
    for kind in ['solid','speckled']:
        if kind=='speckled':
            a,b=[np.where(p,gen.integers(1,4,p.shape),0) for p in (a,b)]
        sheets[kind]=[(f'Would rotating one object match the other? {render(x,".xyz")} vs {render(y,".xyz")}?'+SUFFIX,i%2==0)
                      for i,(x,y) in enumerate(zip(a,b,strict=True))]
    return sheets

# ------------------------=
# FUNC: compare
# DESC: Freeze both model identities before drawing the independent replication seed.
# ------------------=
def compare():
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    models=read(ROOT/'artifacts/versions.json')['versions']
    version=os.environ.get('ARIAES_BLIND_VERSION','0.10.0')
    frozen={k:models[k]['bank'] for k in (models[version]['parent'],version)}
    seed=int(sys.argv[1]) if len(sys.argv)>1 else secrets.randbits(64)
    result=dict(build=out.name,seed=seed,banks=frozen,panels={})
    (out/'lock.json').write_text(json.dumps(result)+'\n')
    for k,sheet in challenge(seed).items():
        panel=dict(key=seal(sheet),n=len(sheet))
        for version,pin in frozen.items():
            bank,model=paths(models[version])
            if digest(run_file(model))!=models[version]['model']:
                raise ValueError('changed model')
            values=probe([BIN/'assess',run_file(model),bank/'core.bin',pin],'binary',[q for q,_ in sheet],1)
            panel[version]=dict(correct=sum(pick([v,0])==1-int(y) for v,(_,y) in zip(values,sheet,strict=True)),margins=values)
            print(k,version,panel[version]['correct'],len(sheet))
        result['panels'][k]=panel
    (out/'blind.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')
    print(out)

if __name__=='__main__':
    compare()
