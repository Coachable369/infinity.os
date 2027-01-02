"""Continue the previous 512 signed-int4 residual experts one at a time on CPU."""
from bench.archive_paths import run_file
import json
import os
from pathlib import Path
import resource
import struct
import sys
import time

import numpy as np
import torch
import torch.nn.functional as F

from cognition import BASE, FIRST, ROOT, SEED, corpus, fingerprint
from core_train import EXPERTS, WIDTH, HIDDEN, MAGIC, GAINS, assign, backbone, digest, features, measure, pack

OFFSET = 52+EXPERTS*WIDTH*4
UP = HIDDEN*(4+WIDTH//2)
STRIDE = UP+WIDTH*(4+HIDDEN//2)

# ------------------------=
# FUNC: unpack
# DESC: Expand low nibble first and restore the signed weights with the original row scales.
# ------------------=
def unpack(buf,rows,cols):
    scale = np.frombuffer(buf,'<f4',rows).copy()[:,None]
    b = np.frombuffer(buf,np.uint8,rows*cols//2,4*rows)
    q = np.stack((b&15,b>>4),axis=-1).reshape(rows,cols).astype(np.float32)-8
    return torch.from_numpy(q*scale)

# ------------------------=
# FUNC: adapt
# DESC: Update both matrices of one pretrained branch, retaining its previous direction and scale.
# ------------------=
def adapt(prior,x,y,head,epochs):
    up = unpack(prior,HIDDEN,WIDTH).requires_grad_()
    down = unpack(prior[UP:],WIDTH,HIDDEN).requires_grad_()
    opt = torch.optim.AdamW([dict(params=[up],lr=.00035),dict(params=[down],lr=.000075)],
                            weight_decay=.01,eps=1e-10,foreach=False)
    for _ in range(epochs):
        for idx in torch.randperm(len(x)).split(96):
            v = x[idx]
            delta = F.linear(F.relu(F.linear(v,up)),down)
            loss = F.cross_entropy(head(v+delta),y[idx])
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_([up,down],1.,error_if_nonfinite=True)
            opt.step()
    a,u = pack(up.detach())
    b,d = pack(down.detach())
    if a==prior[:UP] or b==prior[UP:] or not torch.isfinite(loss):
        raise ArithmeticError('expert did not update')
    return a+b,u,d

# ------------------------=
# FUNC: reroute
# DESC: Retain existing expert identities and move unoccupied routes to underrepresented states.
# ------------------=
def reroute(x,old):
    centers = old
    for _ in range(6):
        ids = assign(x,centers)
        sums = torch.zeros_like(centers).index_add_(0,ids,x)
        empty = sums.norm(dim=1)==0
        if empty.any():
            worst = (x*centers[ids]).sum(1).topk(int(empty.sum()),largest=False).indices
            sums[empty] = x[worst]
        centers = F.normalize(sums)
    ids = assign(x,centers)
    counts = ids.bincount(minlength=EXPERTS)
    if counts.min()==0:
        raise ArithmeticError('empty route')
    return centers,ids,counts

# ------------------------=
# FUNC: train_bank
# DESC: Verify provenance, fit all branches, and choose one global gain on calibration data only.
# ------------------=
def train_bank(folder,first=False,recall=False,consolidate=False):
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    source = ROOT/'artifacts/recall' if consolidate else ROOT/'artifacts/cognition' if recall else BASE if first else FIRST
    epochs = 2 if first else 1
    info = json.loads((source/'core.json').read_text())
    parent = ROOT/'runs'/info['build']/'core.bin'
    parent = Path(os.environ.get('ARIAES_RECALL_BANK' if consolidate else 'ARIAES_COGNITIVE_BANK' if recall else 'ARIAES_GENERAL_BANK' if first else 'ARIAES_FIRST_BANK',parent))
    parent_hash = digest(parent)
    if parent_hash!=info['sha256']:
        raise ValueError('parent digest')
    prior = memoryview(parent.read_bytes())
    header = struct.pack('<8sIII',MAGIC,WIDTH,HIDDEN,EXPERTS)
    if len(prior)!=OFFSET+EXPERTS*STRIDE+4 or prior[:52]!=header+bytes.fromhex(digest(run_file(source))):
        raise ValueError('unpaired bank')
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir(parents=True)
    if recall or consolidate:
        from recall import continuation
        _,vocab,_,groups,_,cal = continuation()
    else:
        _,vocab,_,groups,_,cal = corpus(not first)
    meta = json.loads((folder/'training.json').read_text())
    if fingerprint(groups)!=meta['train_sha256'] or meta['sha256' if consolidate else 'parent']!=digest(run_file(source)):
        raise ValueError('replay drift')
    extra = {}
    if consolidate:
        from transfer_curriculum import expand
        extra = expand(vocab,groups,cal)
        print('curriculum',extra,flush=True)
    model = backbone(vocab,run_file(folder))
    rows = [r for g,group in groups.items() if g!='image' for r in group]
    x,y = features(model,rows)
    old = torch.from_numpy(np.frombuffer(prior,'<f4',EXPERTS*WIDTH,52).copy().reshape(EXPERTS,WIDTH))
    if consolidate:
        centers = old
        ids = assign(x,centers)
        counts = ids.bincount(minlength=EXPERTS)
        if counts.min()==0:
            raise ArithmeticError('empty parent route')
    else:
        centers,ids,counts = reroute(x,old)
    print(out,len(x),counts.min().item(),counts.max().item(),round(time.monotonic()-start,2))
    a,b = features(model,cal)
    routes = assign(a,centers)
    scores = np.zeros((len(GAINS),3))
    tmp = out/'core.tmp'
    order = torch.argsort(ids).split(counts.tolist())
    with tmp.open('wb') as f:
        f.write(header+bytes.fromhex(meta['sha256']))
        f.write(centers.numpy().astype('<f4').tobytes())
        for i,idx in enumerate(order):
            pos = OFFSET+i*STRIDE
            packed,u,d = adapt(prior[pos:pos+STRIDE],x[idx],y[idx],model.output,epochs)
            f.write(packed)
            take = routes==i
            measure(scores,model.output,a[take],b[take],u,d)
            if (i+1)%32==0:
                print(i+1,'updated',round(time.monotonic()-start,2))
        choice = int(scores[:,0].argmin())
        f.write(struct.pack('<f',GAINS[choice]))
    if not np.isfinite(scores).all() or not (scores[:,2]==len(b)).all():
        raise ArithmeticError('invalid calibration')
    report = dict(build=out.name,device=str(x.device),threads=torch.get_num_threads(),seed=SEED,
                  torch=torch.__version__,numpy=np.__version__,epochs=epochs,train_examples=len(rows),
                  train_tokens=len(x),presentations=len(x)*epochs,backbone=meta['parameters'],
                  backbone_sha256=meta['sha256'],parent_sha256=parent_hash,centroids=centers.numel(),
                  expert_parameters=EXPERTS*2*WIDTH*HIDDEN,updated=len(order),route_tokens=counts.tolist(),
                  gain=GAINS[choice],calibration=[dict(gain=g,nll=float(l/n),correct=int(c),tokens=int(n))
                                                 for g,(l,c,n) in zip(GAINS,scores,strict=True)],
                  bytes=tmp.stat().st_size,sha256=digest(tmp),seconds=round(time.monotonic()-start,2),
                  rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    if consolidate:
        report.update(extra=extra,train_sha256=fingerprint(groups))
    (out/'core.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    (out/'bank.id').write_text(out.name+'\n')
    (out/'core.sha256').write_text(report['sha256']+'\n')
    tmp.replace(out/'core.bin')
    print('gain',GAINS[choice],report['sha256'])

if __name__=='__main__':
    folder = (ROOT/'runs'/sys.argv[1]).resolve()
    folder.relative_to(ROOT)
    if sys.argv[2:] not in ([],['--first'],['--recall'],['--consolidate']):
        raise SystemExit('expected --first, --recall or --consolidate')
    train_bank(folder,first="--first" in sys.argv,recall="--recall" in sys.argv,consolidate="--consolidate" in sys.argv)
