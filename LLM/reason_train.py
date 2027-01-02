"""CPU continuation with delayed causal attention, permutation supervision and concept alignment."""
from bench.archive_paths import run_file
import hashlib
import json
import math
import os
import random
import resource
import sys
import time
from pathlib import Path
import torch
from torch.nn import functional as F
from train import ROOT, Ariaes, SPECIAL, export, WIDTH, HEADS
from corpus import words
from cognition import CHAINS, BINARY, LETTERS, fingerprint
from recall import continuation, EXTRA
from core_train import backbone, digest
from transfer_curriculum import expand

SEED = 840161
SOURCE = ROOT/'artifacts/recall'
BANK = ROOT/'bench/results/standard/core.json'
# Ordinary language fields. Expose membership by learning across multiple pairings in each field.
TOPICS = [s.split() for s in """
amber red black white orange brown yellow pink green blue purple violet turquoise indigo cyan silver gold
summer winter autumn spring
circle square diamond rectangle star triangle oval heart moon ring cube sphere hexagon polygon
east north south west northeast southwest southeast northwest
january february march april may june july august september october november december
monday tuesday wednesday thursday friday saturday sunday
cat dog elephant tiger kitten puppy mouse lion bear rabbit horse monkey pig sheep cow goat deer dolphin fox wolf camel
bike bicycle truck bus van train taxi plane helicopter jet motorcycle boat ship submarine scooter car tram ferry automobile
knife hammer saw drill screwdriver wrench scissors pliers chisel axe shovel rake file spade mallet
bread cheese sandwich apple pear cake pasta pizza rice soup beef chicken tomato potato salad orange banana peach cereal fish
piano drum guitar flute violin trumpet harp cello saxophone
bed chair table couch sofa cupboard wardrobe stool dresser desk
cotton silk linen wool nylon leather denim
eye foot hand head finger arm leg ear mouth nose neck shoulder toe
gold iron copper steel lead tin silver brass platinum
flower grass tree shrub moss vine fern bush
rose daisy orchid tulip lily sunflower
mars earth venus saturn jupiter neptune mercury uranus
doctor nurse teacher farmer cook painter driver engineer artist writer dentist
mother father daughter son brother uncle aunt cousin sister grandmother grandfather
river lake ocean sea pond stream bay
hour second minute day year week month decade
""".strip().splitlines()]
LINKS = CHAINS+EXTRA+[s.split() for s in """
desirable useful helpful
lucky fortunate blessed
correct accurate exact
rapid fast speedy
dull boring tedious
dangerous risky unsafe
wide broad expansive
weak feeble frail
quiet silent still
joyful cheerful happy
thankful grateful appreciative
improve enhance better
answer reply response
""".strip().splitlines()]

# ------------------------=
# FUNC: curriculum
# DESC: Generate training and development rows separately with no test forms, response keys or operator calls.
# ------------------=
def curriculum():
    rng = random.Random(SEED)
    groups = {k:[] for k in ('memory','mapping','analogy','concept','meaning')}
    seen = set()
    # ------------------------=
    # FUNC: add
    # DESC: Deduplicate normalized inputs and retain explicit study and distraction boundaries.
    # ------------------=
    def add(group,q,label,study=0,query=0):
        seq = tuple(words(q,True))
        if seq not in seen:
            groups[group].append((q,label,study,query))
            seen.add(seq)
    for _ in range(13500):
        n = rng.randint(3,9)
        seq = rng.choices('0123456789',k=n)
        seq[rng.randint(1,n-1)] = seq[0]
        j = rng.randrange(n)
        start = rng.choice(['remember digits','learn numbers','store digits','remember numbers'])+' '+' '.join(seq)
        delay = rng.choice(['wait','pause','next'])+' '+' '.join(rng.choices(LETTERS,k=5))
        ask = rng.choice(['now which digit at','then which number at','now what number at','now which number at'])
        add('memory',f'{start} {delay} {ask} {j+1}',seq[j],n+3,n+9)
        if _<4500:
            vals = rng.sample(LETTERS,9)
            table = ' '.join(f'{i+1} {v}' for i,v in enumerate(vals))
            add('mapping',rng.choice(['code','map','table'])+' '+table+rng.choice([' which symbol for ',' what letter for ',' which letter for '])+str(j+1),vals[j])
        if _<10000:
            n = rng.choice([3,3,3,4])
            syms = rng.sample(LETTERS+'0123456789',2*n)
            a,c = syms[:n],syms[n:]
            p = rng.sample(range(n),n)
            t = p.copy()
            if rng.getrandbits(1):
                u,v = rng.sample(range(n),2)
                t[u],t[v] = t[v],t[u]
            pieces = [' '.join(x) for x in (a,[a[i] for i in p],c,[c[i] for i in t])]
            fmt = rng.choice(['if {} to {} then {} to {}','if {} becomes {} and {} becomes {}',
                              'does {} become {} when {} becomes {}','if {} maps {} then {} maps {}',
                              '{} to {} and {} to {}'])
            add('analogy',fmt.format(*pieces)+BINARY,'A' if t==p else 'B')
    for key,pool in [('meaning',LINKS),('concept',TOPICS)]:
        patterns = (['are {} and {} alike','is {} similar in meaning to {}','do {} and {} have similar meanings',
                     'is the meaning of {} close to {}','are {} and {} similar words','is {} similar to {}']
                    if key=='meaning' else ['are {} and {} in one group','do {} and {} belong together',
                      'are {} and {} the same kind','are {} and {} the same type','are {} and {} the same sort of thing',
                      'are {} and {} a common kind of thing'])
        for _ in range(13000):
            group = rng.choice(pool)
            a,b = rng.sample(group,2)
            if key=='meaning' and abs(group.index(a)-group.index(b))!=1:
                continue
            negative = rng.choice(rng.choice(pool))
            if any(a in g and negative in g for g in pool):
                continue
            fmt = rng.choice(patterns)
            for other in (b,negative):
                add(key,fmt.format(a,other)+BINARY,'A' if other==b else 'B')
    for rows in groups.values():
        rng.shuffle(rows)
    return groups

# ------------------------=
# FUNC: signature
# DESC: Bind raw training inputs, masks, split order and labels to a reproducible fingerprint.
# ------------------=
def signature(data):
    return hashlib.sha256(json.dumps(data,separators=(',',':')).encode()).hexdigest()

# ------------------------=
# FUNC: prepare
# DESC: Preserve parent weights and initialize new tokens without consulting evaluation vocabulary.
# ------------------=
def prepare(groups,old):
    terms = {w for rows in groups.values() for q,_,_,_ in rows for w in words(q,True)}
    terms.update('category categories kind types figure identical related equivalent equivalent matches'.split())
    vocab = SPECIAL+sorted(set(old[len(SPECIAL):])|terms)
    if len(vocab)>2304:
        raise ValueError(len(vocab))
    model = Ariaes(len(vocab)).cpu()
    ids = {w:i for i,w in enumerate(vocab)}
    parent = backbone(old,run_file(SOURCE))
    with torch.no_grad():
        for p,t in zip(model.parameters(),parent.parameters(),strict=True):
            if p.shape==t.shape:
                p.copy_(t)
            else:
                p[[ids[v] for v in old]] = t
    model.pixels.requires_grad_(False)
    rows = {}
    for k,group in groups.items():
        rows[k] = [([2]+[ids[w] for w in words(q,True)]+[3],ids[y],a,b) for q,y,a,b in group]
    return model,vocab,ids,rows

# ------------------------=
# FUNC: states
# DESC: Match production causality. Query tokens can only attend to the distractor and later positions.
# ------------------=
def states(net,rows):
    seq,y,a,b = zip(*rows)
    end = torch.tensor(list(map(len,seq)))-1
    n,l = len(seq),int(end.max())+1
    x = torch.tensor([s+[0]*(l-len(s)) for s in seq])
    h = net.token(x)+net.position.weight[:l]
    if not any(a):
        h = net.layers(h)
    else:
        pos = torch.arange(l)
        valid = (pos[:,None]>=pos[None,:]) & ((pos[None,:,None]<torch.tensor(b)[:,None,None]) |
                (pos[None,None,:]>=torch.tensor(a)[:,None,None]))
        for block in net.layers:
            q,k,v = block.qkv(F.rms_norm(h,(WIDTH,),eps=1e-5)).reshape(n,l,3,HEADS,32).permute(2,0,3,1,4).unbind(0)
            attended = F.scaled_dot_product_attention(q,k,v,attn_mask=valid[:,None])
            h = h+block.out(attended.transpose(1,2).reshape(n,l,WIDTH))
            h = h+block.down(F.relu(block.up(F.rms_norm(h,(WIDTH,),eps=1e-5))))
    return F.rms_norm(h[torch.arange(n),end],(WIDTH,),eps=1e-5),torch.tensor(y)

# ------------------------=
# FUNC: evaluate
# DESC: Compute next-token loss and unrestricted first-token accuracy on untouched development examples.
# ------------------=
@torch.no_grad()
def evaluate(model,dev):
    result = {}
    for k,rows in dev.items():
        loss,correct = 0.,0
        for i in range(0,len(rows),64):
            x,y = states(model,rows[i:i+64])
            logits = model.output(x)
            loss += F.cross_entropy(logits,y,reduction='sum').item()
            correct += int((logits.argmax(1)==y).sum())
        result[k] = dict(n=len(rows),nll=loss/len(rows),correct=correct)
    return result

# ------------------------=
# FUNC: run
# DESC: Continue the actual quantized parent, retain Adam moments, and track gradients and validation curves.
# ------------------=
def run():
    start = time.monotonic()
    torch.set_num_threads(4)
    torch.set_num_interop_threads(1)
    torch.use_deterministic_algorithms(True)
    torch.manual_seed(SEED)
    rng = random.Random(SEED)
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    groups = curriculum()
    _,old,_,previous,_,cal = continuation()
    prior = json.loads(BANK.read_bytes())
    if expand(old,previous,cal)!=prior['extra'] or fingerprint(previous)!=prior['train_sha256']:
        raise ValueError('changed parent curriculum')
    model,vocab,ids,rows = prepare(groups,old)
    dev = {k:v[:256] for k,v in rows.items()}
    train = {k:v[256:] for k,v in rows.items()}
    mapping = [ids[v] for v in old]
    replay = [([mapping[t] for t in x],mapping[y[0]],0,0) for g in ('language','bridges','meaning')
              for x,y,_ in previous[g]]
    train['replay'] = replay
    training = dict(build=folder.name,device='cpu',seed=SEED,threads=4,torch=torch.__version__,
                    parent=prior['backbone_sha256'],parent_bank=prior['sha256'],vocab=len(vocab),
                    data=signature(groups),counts={k:len(v) for k,v in train.items()},curve=[])
    training['initial'] = evaluate(model,dev)
    print(folder,training,flush=True)
    optimizer = torch.optim.AdamW(model.parameters(),lr=.0015,weight_decay=.01)
    pairs = torch.tensor([(ids[a],ids[b]) for c in LINKS for a,b in zip(c,c[1:])])
    steps = 2400
    schedule = ['memory','analogy','concept','mapping','meaning','memory','analogy','concept','replay','memory']
    tokens = examples = clips = 0
    used = set()
    norms,losses = [],[]
    for i in range(steps):
        task = schedule[i%len(schedule)]
        batch = rng.sample(train[task],48)
        used.update(tuple(x) for x,_,_,_ in batch)
        examples += len(batch)
        tokens += sum(len(x)+1 for x,_,_,_ in batch)
        for group in optimizer.param_groups:
            group['lr'] = .0015*min((i+1)/70,1.)*(.15+.85*math.cos(math.pi*i/(2*steps))**2)
        h,y = states(model,batch)
        loss = F.cross_entropy(model.output(h),y)
        if task=='meaning':
            a,b = model.token(pairs).unbind(1)
            loss = loss+.5*(1-F.cosine_similarity(a,b)).mean()
        optimizer.zero_grad(set_to_none=True)
        loss.backward()
        norm = float(torch.nn.utils.clip_grad_norm_(model.parameters(),1.,error_if_nonfinite=True))
        norms.append(norm)
        clips += int(norm>1)
        losses.append(float(loss.detach()))
        optimizer.step()
        if (i+1)%400==0:
            record = dict(step=i+1,loss=sum(losses[-400:])/400,dev=evaluate(model,dev))
            training['curve'].append(record)
            print(i+1,record,round(time.monotonic()-start,2),flush=True)
    torch.save(dict(model=model.state_dict(),optimizer=optimizer.state_dict(),rng=rng.getstate(),
                    torch_rng=torch.get_rng_state(),step=steps,vocab=vocab),folder/'state.pt')
    path = folder/'ariaes.bin'
    path.write_bytes(export(model,vocab))
    training.update(steps=steps,optimizer='AdamW',optimizer_sha256=digest(folder/'state.pt'),sha256=digest(path),
                    examples=examples,unique=len(used),tokens=tokens,clipped=clips,max_norm=max(norms),
                    median_norm=sorted(norms)[steps//2],seconds=round(time.monotonic()-start,3),
                    peak_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    meta = folder/'training.json'
    meta.write_text(json.dumps(training,indent=2,allow_nan=False)+'\n')
    training['quantized'] = evaluate(backbone(vocab,path),dev)
    meta.write_text(json.dumps(training,indent=2,allow_nan=False)+'\n')
    print(training['quantized'],training['seconds'],flush=True)

if __name__=='__main__':
    run()
