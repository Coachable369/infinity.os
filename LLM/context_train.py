"""Build a CPU lexical prior and fit a comparison head for rotation-pooled voxel sets."""
import json
import os
import struct
import time
from pathlib import Path
import torch
import torch.nn.functional as F
from meaning_train import graph, ROOT, digest, SEED

GLOVE=Path('build/ariaes/glove50.txt')
SHA='d8f717f8dd4b545cb7f418ef9f3d0c3e6e68a6f48b97d32f8b7aae40cb31f96f'
LEX='20261231T052608721716Z-95220'

# ------------------------=
# FUNC: lexical
# DESC: Center distributional vectors and propagate local sense evidence without adding transitive labels.
# ------------------=
def lexical():
    names,ids,links,near,held,opposites=graph()
    src=ROOT/'runs'/LEX
    prior=json.loads((src/'training.json').read_bytes())
    if digest(GLOVE)!=SHA or digest(src/'meaning.pt')!=prior['optimizer_sha256'] or prior.get('bridges'):
        raise ValueError('unexpected lexical inputs')
    old=torch.load(src/'meaning.pt',map_location='cpu',weights_only=True)
    if names!=old['vocab']:
        raise ValueError('dictionary drift')
    learned=F.normalize(old['table']['weight'])
    rows={}
    with GLOVE.open() as source:
        for i,line in enumerate(source):
            word,values=line.rstrip().split(' ',1)
            if word in ids or (i<45000 and word.isascii() and word.isalpha() and 2<=len(word)<=24):
                rows[word]=list(map(float,values.split()))
    vocab=sorted(set(names)|rows.keys())
    idx={w:i for i,w in enumerate(vocab)}
    order=torch.tensor([idx[w] for w in rows])
    values=torch.tensor(list(rows.values()))
    table=torch.zeros(len(vocab),50)
    table[order]=F.normalize(values-values.mean(0))
    a,b=torch.tensor([(idx[x],idx[y]) for x in sorted(links) for y in sorted(links[x])]).T
    neighbors=torch.zeros_like(table).index_add_(0,a,table[b])
    vectors=F.normalize(table+.35*F.normalize(neighbors))
    weights=torch.zeros(len(vocab),96)
    weights[[idx[x] for x in names]]=learned
    # Select the distributional cutoff on reserved dictionary edges and contrasting antonyms.
    pos=[(idx[x],idx[y]) for x,y in held if x in rows and y in rows]
    neg=[(idx[x],idx[y]) for x,y in opposites if x in rows and y in rows]
    p,q=torch.tensor(pos).T
    u,v=torch.tensor(neg).T
    good=(vectors[p]*vectors[q]).sum(1)
    bad=(vectors[p]*vectors[q.roll(1)]).sum(1)
    hard=(vectors[u]*vectors[v]).sum(1)
    curve=[]
    for i in range(15,36):
        t=i/50
        rate=float((good>t).float().mean())
        true_neg=float((bad<t).float().mean())
        rejected=float((hard<t).float().mean())
        curve.append(dict(cut=t,recall=rate,random=true_neg,antonym=rejected,
                          score=.5*rate+.3*true_neg+.2*rejected))
    threshold=max(curve,key=lambda r:r['score'])['cut']
    return vocab,weights,vectors,threshold,dict(source=LEX,glove=SHA,wordnet=prior['wordnet'],
        curve=curve,cut=threshold,dev=len(pos),opposites=len(neg),vocab=len(vocab),matched=len(rows))

# ------------------------=
# FUNC: fit_solid
# DESC: Learn affine evidence from pooled occupancy discrepancies over random training solids.
# ------------------=
def fit_solid():
    import itertools
    rotations=[]
    for p in itertools.permutations(range(3)):
        for s in itertools.product([-1.,1.],repeat=3):
            m=torch.eye(3)[:,p]*torch.tensor(s)
            if torch.det(m)>0:
                rotations.append(m)
    group=torch.stack(rotations)
    chunks=[]
    for n in (5,7,14,16):
        points=torch.rand(512,64).topk(n).indices
        a=torch.stack([points%4,(points//4)%4,points//16],2).float()
        b=a@group[torch.randint(24,(len(a),))]
        b[1::2,:,0]*=-1
        b[3::4]=b[3::4].roll(1,0)
        left=a[:,None]@group
        left-=left.amin(2,keepdim=True)
        b-=b.amin(1,keepdim=True)
        delta=(left[:,:,:,None,:]-b[:,None,None,:,:]).abs().sum(-1)
        missing=(delta.amin(-1)>0).sum(-1).amin(1)
        labels=(torch.arange(len(a))%2==0)
        # Omit symmetric negatives that are indistinguishable after rotation.
        valid=labels|(missing>0)
        chunks.append(torch.stack([missing[valid],labels[valid].long()],1).float())
    data=torch.cat(chunks)
    x,y=data.T
    # A single misplaced cell is sufficient. Balance the decision boundary
    # against distant negatives by giving each mismatch one vote.
    x=x.clamp_max(1)
    net=torch.nn.Linear(1,1)
    opt=torch.optim.Adam(net.parameters(),lr=.12)
    for _ in range(300):
        logits=net(x[:,None]).flatten()
        loss=F.binary_cross_entropy_with_logits(logits,y)
        opt.zero_grad()
        loss.backward()
        opt.step()
    w=net.weight.item()
    b=net.bias.item()
    if not w+b<0<b:
        raise ValueError('failed occupancy fit')
    return net,opt,dict(n=len(x),weight=w,bias=b,loss=loss.item(),steps=300)

# ------------------------=
# FUNC: train
# DESC: Export versioned CPU-only weights and retain the source digests and optimizer state.
# ------------------=
def train():
    torch.set_num_threads(4)
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    start=time.monotonic()
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    vocab,weights,vectors,cut,stats=lexical()
    model,opt,solid=fit_solid()
    torch.save(dict(table=weights,vectors=vectors,vocab=vocab,solid=model.state_dict(),
                    optimizer=opt.state_dict(),rng=torch.get_rng_state()),out/'meaning.pt')
    encoded=(torch.cat([weights,vectors],1)*127).round().to(torch.int8).numpy()
    with (out/'meaning.bin').open('wb') as f:
        f.write(struct.pack('<8sIfff',b'ORBL02\0\0',len(vocab),cut,solid['weight'],solid['bias']))
        for name,row in zip(vocab,encoded,strict=True):
            f.write(name.encode().ljust(24,b'\0')+row.tobytes())
    stats.update(device='cpu',seed=SEED,build=out.name,solid=solid,seconds=time.monotonic()-start,
                 optimizer_sha256=digest(out/'meaning.pt'),sha256=digest(out/'meaning.bin'))
    (out/'training.json').write_text(json.dumps(stats,indent=2,allow_nan=False)+'\n')
    print(cut,solid,stats['vocab'],stats['sha256'])

if __name__=='__main__':
    train()
