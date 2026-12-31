"""Experimental CPU neural operators for structured observations. No test templates, keys or item IDs."""
import hashlib
import json
import os
from pathlib import Path
import struct
import sys
import zipfile
import torch
from torch import nn
import torch.nn.functional as F

ROOT = Path(__file__).resolve().parent
SEED = 6691528

class Operators(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Use a common latent store for serial recall and binding an arbitrary table to its keys.
    # ------------------=
    def __init__(self,n):
        super().__init__()
        self.write = nn.Embedding(9,16)
        self.value = nn.Embedding(10,16)
        self.read = nn.Embedding(9,16)
        self.decode = nn.Linear(16,10)
        self.visual = nn.Sequential(nn.Linear(36,32),nn.Tanh(),nn.Linear(32,32))
        self.distance = nn.Linear(32,1)
        self.relation = nn.Sequential(nn.Linear(18,64),nn.GELU(),nn.Linear(64,1))
        self.vectors = nn.Embedding(n,48)

    # ------------------------=
    # FUNC: store
    # DESC: Compress variable length streams into a fixed-size latent state with no token cache.
    # ------------------=
    def store(self,x):
        return self.write.weight[:x.size(1)].T @ self.value(x)

    # ------------------------=
    # FUNC: retrieve
    # DESC: Decode exclusively from the delayed latent state and learned query vector.
    # ------------------=
    def retrieve(self,state,q):
        return self.decode(self.read(q).unsqueeze(1).bmm(state).squeeze(1))

    # ------------------------=
    # FUNC: shapes
    # DESC: Pool learned Siamese similarities over quarter-turn views of a pixel field.
    # ------------------=
    def shapes(self,x,y):
        views = torch.stack([x.rot90(k,(-2,-1)) for k in range(4)],1)
        delta = self.visual(views.flatten(2))-self.visual(y.flatten(1))[:,None]
        return self.distance(delta.square()).amax(dim=1).flatten()

    # ------------------------=
    # FUNC: transform
    # DESC: Learn whether two transformations share a relationship regardless of symbol identity.
    # ------------------=
    def transform(self,a,b,c,d):
        left = (a[:,:,None]==b[:,None,:]).flatten(1)
        right = (c[:,:,None]==d[:,None,:]).flatten(1)
        return self.relation(torch.cat([left,right],1).float()).flatten()

    # ------------------------=
    # FUNC: meaning
    # DESC: Estimate word proximity from normalized learned embeddings.
    # ------------------=
    def meaning(self,left,right):
        return 16*(F.cosine_similarity(self.vectors(left),self.vectors(right))-.4)

# ------------------------=
# FUNC: families
# DESC: Extract broad first-sense noun neighborhoods and lexical bridge edges independently of probes.
# ------------------=
def families():
    from relations import ARCHIVE,SHA
    from cognition import CHAINS
    from recall import EXTRA,continuation
    if hashlib.sha256(ARCHIVE.read_bytes()).hexdigest()!=SHA:
        raise ValueError('WordNet changed')
    words = set(continuation()[1])
    links = [c[i:i+2] for c in CHAINS+EXTRA for i in (0,1)]
    with zipfile.ZipFile(ARCHIVE) as z:
        entries = {}
        for line in z.read('wordnet/data.noun').decode('ascii').splitlines():
            if not line.startswith(' '):
                k,field,*_ = line.split()
                entries[k] = field
        groups = {}
        for line in z.read('wordnet/index.noun').decode('ascii').splitlines():
            if line.startswith(' '):
                continue
            p = line.split()
            if p[0] in words and p[0].isalpha():
                groups.setdefault(entries[p[-int(p[2])]],[]).append(p[0])
    # Use distinct vector rows for category and similarity, since synonyms and co-hyponyms differ.
    return links,[['n.'+w for w in row] for row in groups.values() if len(row)>1]

# ------------------------=
# FUNC: train
# DESC: Fit independent numerical operators and word representations on CPU, using no evaluator imports.
# ------------------=
def train():
    import random
    torch.manual_seed(SEED)
    torch.use_deterministic_algorithms(True)
    rng = random.Random(SEED)
    links,nouns = families()
    names = sorted({w for row in links+nouns for w in row})
    ids = {w:i for i,w in enumerate(names)}
    net = Operators(len(names)).cpu()
    opt = torch.optim.AdamW(net.parameters(),lr=.025)
    b = 128
    for step in range(800):
        n = rng.randint(3,9)
        # Training sequences always contain a duplicate. Evaluation uses distinct symbols.
        seq = torch.randint(10,(b,n))
        j = torch.randint(1,n,(b,))
        row = torch.arange(b)
        seq[row,j] = seq[:,0]
        q = torch.randint(n,(b,))
        recall = F.cross_entropy(net.retrieve(net.store(seq),q),seq[row,q])
        # Train on Bernoulli textures, never connected walk shapes.
        x = (torch.rand(b,6,6)<rng.uniform(.2,.7)).float()
        y = x.rot90(rng.randrange(4),(-2,-1))
        yes = torch.rand(b)>.5
        target = torch.where(yes[:,None,None],y,torch.flip(y,[-1]))
        visual = F.binary_cross_entropy_with_logits(net.shapes(x,target),yes.float())
        p = torch.rand(b,3).argsort(1)
        t = torch.rand(b,3).argsort(1)
        t[:b//2] = p[:b//2]
        a,c = torch.rand(b,3).argsort(1),torch.rand(b,3).argsort(1)+3
        logits = net.transform(a,a.gather(1,p),c,c.gather(1,t))
        relation = F.binary_cross_entropy_with_logits(logits,(p==t).all(1).float())
        pairs = []
        for _ in range(b):
            pool = links if rng.random()<.5 else nouns
            u,v = rng.sample(rng.choice(pool),2)
            pairs.append((ids[u],ids[v]))
        l,r = torch.tensor(pairs).T
        meaning = F.softplus(-net.meaning(l,r)).mean()+F.softplus(net.meaning(l,r.roll(1))).mean()
        loss = recall+visual+relation+meaning
        opt.zero_grad(set_to_none=True)
        loss.backward()
        torch.nn.utils.clip_grad_norm_(net.parameters(),2.,error_if_nonfinite=True)
        opt.step()
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    path = folder/'operators.pt'
    torch.save(dict(weights=net.state_dict(),names=names),path)
    record = dict(build=folder.name,seed=SEED,device='cpu',steps=step+1,batch=b,words=len(names),
                  parameters=sum(t.numel() for t in net.parameters()),bytes=path.stat().st_size,
                  sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    (folder/'operators.json').write_text(json.dumps(record,indent=2)+'\n')
    print(record)

# ------------------------=
# FUNC: load
# DESC: Verify the exact trained state before loading only tensors and vocabulary on CPU.
# ------------------=
def load(folder):
    path = folder/'operators.pt'
    meta = json.loads((folder/'operators.json').read_bytes())
    if hashlib.sha256(path.read_bytes()).hexdigest()!=meta['sha256']:
        raise ValueError('changed operator weights')
    raw = torch.load(path,map_location='cpu',weights_only=True)
    ids = {w:i for i,w in enumerate(raw['names'])}
    net = Operators(len(ids))
    net.load_state_dict(raw['weights'])
    return net.eval(),ids

if __name__=='__main__':
    torch.set_num_threads(1)
    if sys.argv[1:]==['train']:
        train()
    else:
        from structured import coding
        net,_ = load(Path(sys.argv[1]))
        with torch.inference_mode():
            for line in sys.stdin:
                sys.stdout.buffer.write(struct.pack('<9f',*coding(net,line.strip())))
                sys.stdout.buffer.flush()
