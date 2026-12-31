"""CPU continuation. Match symbols across distractors and align new lexical neighborhoods."""
import random
import torch
import torch.nn.functional as F
from cognition import corpus, BINARY, LETTERS, CHAINS
from corpus import words
from general import CAPACITY
from train import SPECIAL, HEADS, WIDTH

EXTRA = [s.split() for s in """
important vital essential
loyal faithful devoted
brave courageous bold
truthful honest sincere
careful cautious wary
polite courteous respectful
generous giving charitable
clearly plainly obviously
brief short concise
genuine real authentic
uncommon rare scarce
plentiful abundant ample
defend protect guard
conceal hide disguise
reveal expose disclose
expand grow enlarge
decrease shrink diminish
permit allow authorize
refuse decline reject
depart leave exit
obtain get receive
discover find uncover
intend plan aim
desire want wish
predict forecast anticipate
inspect examine study
collect gather assemble
ruin destroy wreck
frequent common usual
valuable precious prized
""".strip().splitlines()]
SEED = 716092
TAIL = len(words(BINARY, True))+1

# ------------------------=
# FUNC: continuation
# DESC: Remap the parent corpus, keep calibration separate and add counterfactual pairs.
# ------------------=
def continuation():
    _,old,_,groups,replay,cal = corpus()
    vocab = SPECIAL+sorted(set(old[len(SPECIAL):]).union(*EXTRA))
    if len(vocab)>CAPACITY:
        raise ValueError(len(vocab))
    ids = {w:i for i,w in enumerate(vocab)}
    mapping = [ids[w] for w in old]
    for g,rows in [*groups.items(),('cal',cal)]:
        for i,(x,y,p) in enumerate(rows):
            rows[i] = ([mapping[t] for t in x], y if g=='image' else [mapping[t] for t in y],p)
    rng = random.Random(SEED)
    seen = {tuple(x) for rows in [*groups.values(),cal] for x,_,_ in rows}
    # ------------------------=
    # FUNC: add
    # DESC: Deduplicate by model input, independent of punctuation or capitalization.
    # ------------------=
    def add(group,q,yes):
        q += BINARY
        x = [2]+[ids[w] for w in words(q,True)]+[3]
        if tuple(x) not in seen:
            seen.add(tuple(x))
            groups[group].append((x,[ids['A' if yes else 'B'],4],q))
    for _ in range(12000):
        alphabet = rng.sample(LETTERS+'0123456789',rng.randint(5,32))
        seq = rng.choices(alphabet,k=rng.randint(4,24))
        item,other = rng.sample([c for c in LETTERS+'0123456789' if c not in seq],2)
        fmt = rng.choice(['was {} in the sequence {}','is {} in the list {}'])
        j = rng.randrange(len(seq))
        seq[j] = other
        add('symbols',fmt.format(item,' '.join(seq)),False)
        seq[j] = rng.choice(seq) if rng.random()<.4 else item
        add('symbols',fmt.format(seq[j],' '.join(seq)),True)
    chains = CHAINS+EXTRA
    for chain in EXTRA:
        for a,b in zip(chain,chain[1:]):
            for left,right in [(a,b),(b,a)]:
                for fmt in ['are {} and {} similar words','is {} another word for {}',
                            'do {} and {} have a similar meaning','can {} mean {}']:
                    other = rng.choice(rng.choice([c for c in chains if c!=chain]))
                    add('language',fmt.format(left,right),True)
                    add('language',fmt.format(left,other),False)
    return old,vocab,mapping,groups,replay,cal

# ------------------------=
# FUNC: symbol_loss
# DESC: Supervise one causal head to find a query match and a second to retrieve its location.
# ------------------=
def symbol_loss(net,x,y,rows):
    h = net.layers[0](net.token(x)+net.position.weight[:x.shape[1]])
    n,l = x.shape
    pos = torch.arange(l)
    valid = (pos>=6)&(pos<torch.tensor([len(r[0])-TAIL for r in rows])[:,None])
    matches = valid & (x==x[:,2:3])
    loss = 0.
    for layer,head in [(1,0),(2,1)]:
        block = net.layers[layer]
        q,k,_ = block.qkv(F.rms_norm(h,(WIDTH,),eps=1e-5)).view(n,l,3,HEADS,-1).unbind(2)
        q,k = q[:,:,head],k[:,:,head]
        if layer==1:
            logits = (q@k.transpose(1,2))/q.size(-1)**.5
            logits = logits.masked_fill(pos[None,:]>pos[:,None],-1e4)
            weights = torch.ones(l)
            weights[2] = 7
            loss = .2*F.cross_entropy(logits[valid],2*matches[valid].long(),weight=weights)
        else:
            query = q[x==3].unsqueeze(1)
            logits = (query*k).sum(-1)/q.size(-1)**.5
            logits = logits.masked_fill(pos>y.ne(0).long().argmax(1)[:,None],-1e4)
            allowed = matches | ((pos==0)&~matches.any(1,keepdim=True))
            loss = loss + .08*(logits.logsumexp(1)-logits.masked_fill(~allowed,-1e4).logsumexp(1)).mean()
        h = block(h)
    return loss+F.cross_entropy(net.output(F.rms_norm(h[y!=0],(WIDTH,),eps=1e-5)),y[y!=0])
