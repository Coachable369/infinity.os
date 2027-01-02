"""CPU-only sparse residual training from the project's own from-scratch Ariaes."""
from bench.archive_paths import run_file
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import struct
import sys
import time

import numpy as np
import torch
from torch.nn import functional as F
from train import ROOT, Ariaes, dataset, batch, WIDTH, HEADS, DEPTH, LIMIT, SIDE

EXPERTS, HIDDEN = 512, 3808
BASE = ROOT/'artifacts/ariaes.bin'
MAGIC = b'ORBC01\0\0'
GAINS = (0., .25, .5, 1., 1.5)
SEED = 27319

# ------------------------=
# FUNC: digest
# DESC: Hash a file in bounded chunks.
# ------------------=
def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()

# ------------------------=
# FUNC: backbone
# DESC: Reconstruct the exact published int8 backbone without using an external checkpoint.
# ------------------=
@torch.no_grad()
def backbone(vocab,base=BASE):
    raw = base.read_bytes()
    assert digest(base) == json.loads((base.parent/'training.json').read_text())['sha256']
    assert struct.unpack_from('<8s6I',raw) == (b'ORBIT01\0',len(vocab),WIDTH,HEADS,DEPTH,LIMIT,SIDE)
    at = 32
    for piece in vocab:
        size = raw[at]
        assert raw[at+1:at+1+size] == piece.encode('ascii')
        at += size+1
    model = Ariaes(len(vocab)).cpu().requires_grad_(False).eval()
    for p in model.parameters():
        scale = np.frombuffer(raw,'<f4',p.shape[0],at)
        at += scale.nbytes
        w = np.frombuffer(raw,'i1',p.numel(),at)
        at += w.nbytes
        p.copy_(torch.from_numpy(w.reshape(p.shape)*scale[:,None]))
    assert at == len(raw)
    return model

# ------------------------=
# FUNC: features
# DESC: Cache teacher-forced answer states only, including the first prediction and end token.
# ------------------=
@torch.no_grad()
def features(model, rows):
    states, targets = [], []
    for at in range(0,len(rows),32):
        x,y = batch(rows[at:at+32],False)
        h = model.layers(model.token(x)+model.position.weight[:x.size(1)])
        states.append(F.rms_norm(h[y!=0],(WIDTH,),eps=1e-5))
        targets.append(y[y!=0])
    return torch.cat(states),torch.cat(targets)

# ------------------------=
# FUNC: assign
# DESC: Bound the score matrix independently of corpus size. Ties choose the first centroid.
# ------------------=
def assign(x, centers):
    return torch.cat([(block @ centers.T).argmax(1) for block in x.split(2048)])

# ------------------------=
# FUNC: router
# DESC: Learn spherical clusters from training states only, replacing empty centers with distant states.
# ------------------=
def router(x):
    pool = x[torch.randperm(len(x))[:32768]]
    centers = F.normalize(pool[:EXPERTS])
    for i in range(14):
        ids = assign(pool,centers)
        sums = torch.zeros_like(centers).index_add_(0,ids,pool)
        empty = sums.norm(dim=1)==0
        if empty.any():
            worst = (pool*centers[ids]).sum(1).topk(int(empty.sum()),largest=False).indices
            sums[empty] = pool[worst]
        centers = F.normalize(sums)
    return centers

# ------------------------=
# FUNC: pack
# DESC: Round once to symmetric signed int4 per row and return the decoded tensor for calibration.
# ------------------=
def pack(w):
    s = w.abs().amax(1,keepdim=True).clamp_min(1e-10)/7
    q = (w/s).round().clamp(-7,7).to(torch.int8)
    pairs = ((q[:,::2]+8) | ((q[:,1::2]+8)<<4)).byte()
    return s.numpy().astype('<f4').tobytes()+pairs.numpy().tobytes(),q.float()*s

# ------------------------=
# FUNC: fit
# DESC: Fit a zero-output residual branch. Release its optimizer before moving to the next expert.
# ------------------=
def fit(x,y,head,steps):
    up = torch.empty(HIDDEN,WIDTH).uniform_(-.12,.12).requires_grad_()
    down = torch.zeros(WIDTH,HIDDEN,requires_grad=True)
    optimizer = torch.optim.AdamW([{'params':[up],'lr':.001},{'params':[down],'lr':.00016}],
                                  weight_decay=.01,eps=1e-10,foreach=False)
    seen = 0
    for _ in range(steps):
        for idx in torch.randperm(len(x)).split(96):
            v = x[idx]
            h = v + F.linear(F.relu(F.linear(v,up)),down)
            loss = F.cross_entropy(head(h),y[idx])
            optimizer.zero_grad(set_to_none=True)
            loss.backward()
            optimizer.step()
            seen += len(idx)
    if not torch.isfinite(loss) or not down.count_nonzero():
        raise ArithmeticError('invalid or untrained expert')
    a,u = pack(up.detach())
    b,d = pack(down.detach())
    return a+b,u,d,seen

# ------------------------=
# FUNC: measure
# DESC: Score compressed predictions by likelihood and token ID, without comparing rendered text.
# ------------------=
@torch.no_grad()
def measure(bucket,head,x,y,u,d):
    if not len(x):
        return
    delta = F.linear(F.relu(F.linear(x,u)),d)
    for i,gain in enumerate(GAINS):
        scores = head(x+gain*delta)
        bucket[i,0] += F.cross_entropy(scores,y,reduction='sum').item()
        bucket[i,1] += (scores.argmax(1)==y).sum().item()
        bucket[i,2] += len(y)

# ------------------------=
# FUNC: augment
# DESC: Perturb prefixes only, excluding ambiguous, overlapping and evaluation prompts from recovery training.
# ------------------=
def augment(train,calib,data):
    reserved = {tuple(x) for rows in data.values() for x,_,_ in rows}
    candidates = {}
    ambiguous = set()
    for split,rows in enumerate((train,calib)):
        for x,y,prompt in rows:
            if len(x)<5:
                continue
            index = 1+int.from_bytes(hashlib.sha256(prompt.encode()).digest()[:4],'little')%(len(x)-2)
            key = tuple(x[:index]+[1]+x[index+1:])
            if key in reserved:
                continue
            if key in candidates and candidates[key][:2] != (split,y):
                ambiguous.add(key)
            candidates[key] = (split,y,prompt)
    extra = [[],[]]
    for key,(split,y,prompt) in candidates.items():
        if key not in ambiguous:
            extra[split].append((list(key),y,prompt))
    return train+extra[0],calib+extra[1]

# ------------------------=
# FUNC: main
# DESC: Train, calibrate and atomically publish a CPU checkpoint with reproducible provenance.
# ------------------=
def main():
    p = argparse.ArgumentParser()
    p.add_argument('--dialogue',type=Path,help='expanded backbone directory with training.json')
    p.add_argument('--clean-only',action='store_true',help='reproduce the clean-state control')
    p.add_argument('--threads',type=int,default=2)
    p.add_argument('--epochs',type=int,default=3)
    args = p.parse_args()
    if min(args.threads,args.epochs)<1:
        p.error('positive threads and epochs required')
    torch.set_num_threads(args.threads)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    start = time.monotonic()
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    base=BASE
    if args.dialogue:
        from dialogue import expanded
        metadata=json.loads((args.dialogue/'training.json').read_text())
        general=metadata.get('general',False)
        vocab,data=expanded(general,metadata.get('contrast',False))
        base=run_file(args.dialogue.resolve())
        base.relative_to(ROOT)
    else:
        vocab,data = dataset()
    model = backbone(vocab,base)
    train,calib = [],[]
    groups = [g for split,g in data if split=='train' and g!='image']
    for group in groups:
        rows = data['train',group]
        for i in torch.randperm(len(rows)).tolist():
            (calib if i%11==0 else train).append(rows[i])
    if not args.clean_only:
        # The backbone already saw clean training prompts. Learn recovery from
        # missing words instead of blindly reinforcing saturated predictions.
        train,calib = augment(train,calib,data)
    x,y = features(model,train)
    centers = router(x)
    ids = assign(x,centers)
    counts = ids.bincount(minlength=EXPERTS)
    print(folder, len(x),'states, routes min/median/max',counts.min().item(),counts.median().item(),counts.max().item())
    assert counts.min()>0
    evaluation = {}
    for name,rows in [('calibration',calib)]+[(g,data['val',g]) for g in groups if ('val',g) in data]:
        a,b = features(model,rows)
        evaluation[name] = (a,b,assign(a,centers),np.zeros((len(GAINS),3)))
    tmp = folder/'core.tmp'
    presentations = 0
    with tmp.open('wb') as f:
        f.write(struct.pack('<8sIII',MAGIC,WIDTH,HIDDEN,EXPERTS))
        f.write(bytes.fromhex(digest(base)))
        f.write(centers.numpy().astype('<f4').tobytes())
        for i in range(EXPERTS):
            mask = ids==i
            packed,u,d,n = fit(x[mask],y[mask],model.output,args.epochs)
            presentations += n
            f.write(packed)
            for a,b,routes,scores in evaluation.values():
                take = routes==i
                measure(scores,model.output,a[take],b[take],u,d)
            if i%32==0:
                print(i+1,'experts trained',round(time.monotonic()-start,2),'s')
        choice = int(evaluation['calibration'][3][:,0].argmin())
        f.write(struct.pack('<f',GAINS[choice]))
    metrics = {}
    for name,(_,_,_,scores) in evaluation.items():
        metrics[name] = [{'gain':g,'nll':float(l/n),'correct':int(c),'tokens':int(n)}
                         for g,(l,c,n) in zip(GAINS,scores)]
    files = ['core_train.py','corpus.py','train.py','data/guide.tsv',str(base.relative_to(ROOT))]
    if args.dialogue:
        files.extend(['dialogue.py','data/dialogue.tsv'])
        if general:
            from general import FILES
            files+=FILES+['general.py','bench/transfer.json','bench/scenarios.json']
    report = dict(build=folder.name,device=str(x.device),torch=torch.__version__,numpy=np.__version__,
                  clean_only=args.clean_only,seed=SEED,threads=args.threads,epochs=args.epochs,train_examples=len(train),
                  calibration_examples=len(calib),train_tokens=len(x),presentations=presentations,
                  backbone=sum(p.numel() for p in model.parameters()),centroids=centers.numel(),
                  expert_parameters=EXPERTS*2*WIDTH*HIDDEN,route_tokens=counts.tolist(),
                  gain=GAINS[choice],scores=metrics,inputs={k:digest(ROOT/k) for k in files},
                  bytes=tmp.stat().st_size,sha256=digest(tmp),seconds=round(time.monotonic()-start,2),
                  rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    (folder/'training.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    tmp.replace(folder/'core.bin')
    print('gain',GAINS[choice],'seconds',report['seconds'],'sha256',report['sha256'])

if __name__=='__main__':
    main()
