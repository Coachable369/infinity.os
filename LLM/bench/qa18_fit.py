"""Local development language only. No evaluator or protected questions."""
import shutil
import random
import time
import resource
from qa14_base import ROOT,require,save,output
from qa17_train import CORPUS
from nsg_model import *
from cag import Frame
from acf.native import Native

DATA=dict(CORPUS)
DATA.update({'opened':'opened|opens|unlocks|opener of','-opened':'was opened by|unlocked by',
             'supports':'supports|carries|bears the weight of','-supports':'is supported by|rests on',
             'like':'resembles in structure|functions like|is analogous to',
             'owns':'owns|possesses|has possession of','-owns':'belongs to|is owned by'})
for key,forms in [('before','was followed by|came ahead of|finished earlier than|has priority over'),
                  ('-before','was preceded by|finished later than|came behind'),
                  ('feeds','gives power to|supplied electricity to|delivered energy to'),
                  ('-feeds','is supplied by|draws current from|runs on energy from'),
                  ('causes','started|started up|set off|activated|led to|generated'),
                  ('above','is higher than|rises above'),('-above','lower down than|is underneath'),
                  ('-heavier','weighs less|is outweighed by'),
                  ('association','rose alongside|coincided with|often accompanied'),
                  ('unknown','waited for|saw|does not know|spoke about|maybe|considered')]:
    DATA[key]+='|'+forms
PEOPLE='actor driver musician mechanic farmer dancer child scientist doctor woman man sailor cook student parent painter baker gardener athlete runner musician artist author carpenter passenger'.split()
OBJECTS='case jar tower box cube beam window basket battery boat engine robot door drum train bridge device wall truck stone generator gear signal bottle pump light'.split()
NAMES='Lark Rowan Sol Dag Beck Iris Gale Hall Seth Kim Hugo Ford Nile Koa Petra Quin'.split()

# ------------------------=
# FUNC: phrases
# DESC: Vary nonsemantic modifiers and direction while holding out full compositions.
# ------------------=
def phrases():
    for label,terms in DATA.items():
        for phrase in terms.split('|'):
            for mod in ('','once ','normally ','quite ','simply ','still ','not ','already '):
                yield tokens(mod+phrase),CLASSES.index(label)

# ------------------------=
# FUNC: anchor
# DESC: Give inverse predicates swapped roles in a shared 128-channel CAG frame.
# ------------------=
def anchor(label):
    a,b=('end','start') if label.startswith('-') else ('start','end')
    return Frame('subject',relations=((a,label.lstrip('-'),b),)).encode()

# ------------------------=
# FUNC: targets
# DESC: Fit to the frozen native specialist input space without updating the expert bank.
# ------------------=
def targets():
    native=Native()
    try:
        vectors=[]
        for k in CLASSES:
            x=native.encode('start '+k.lstrip('-')+' end' if not k.startswith('-') else 'end '+k[1:]+' start')
            vectors.append(anchor(k) if x is None else x)
        return F.normalize(torch.tensor(np.stack(vectors),dtype=torch.float32),dim=1)
    finally:
        native.close()

# ------------------------=
# FUNC: fit
# DESC: Joint contrastive grounding, specialist alignment and directional classification.
# ------------------=
def fit(net,data,epochs=8):
    optim=torch.optim.AdamW(net.parameters(),lr=.004)
    anchors=targets()
    rng=random.Random(1739)
    rows=list(data)
    log=[]
    for epoch in range(epochs):
        rng.shuffle(rows)
        hits=0
        for start in range(0,len(rows),64):
            batch=rows[start:start+64]
            x=pack([s for s,y in batch])
            gold=torch.tensor([y for s,y in batch])
            z=net.project(x)
            logits=net.relation(z)
            u=F.normalize(z,dim=1)
            same=gold[:,None]==gold[None,:]
            align=(u@u.T-same.float()).square().mean()
            loss=F.cross_entropy(logits,gold)+.25*align+.2*(1-(u*anchors[gold]).sum(1)).mean()
            optim.zero_grad()
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(),1.)
            optim.step()
            hits+=int((logits.argmax(1)==gold).sum())
        log.append([float(loss.detach()),hits,len(rows)])
    return log

# ------------------------=
# FUNC: validate
# DESC: Check paraphrases, reversals and non-equivalence on a separated development partition.
# ------------------=
def validate(net):
    tests=[('switched on','causes'),('well above','above'),('far below','-above'),
           ('contained within','inside'),('eventually comes before','before'),('only after','-before'),
           ('receives power from','-feeds'),('provides power to','feeds'),('located west of','left'),
           ('directly east of','-left'),('much heavier than','heavier'),('much lighter than','-heavier')]
    with torch.inference_mode():
        z=net.project(pack([tokens(q) for q,_ in tests]))
        y=net.relation(z).argmax(1)
        return [(q,k,CLASSES[i]) for (q,k),i in zip(tests,y)]

if __name__=='__main__':
    out=output()
    require(shutil.disk_usage(ROOT).free>536870912)
    net=cpu()
    start=time.process_time()
    log=fit(net,phrases())
    pin=write(net,out/'encoder.bin')
    after=restore(out/'encoder.bin',pin)
    checks=validate(after)
    save(out,'fit',dict(pin=pin,epochs=log,checks=checks,cpu=time.process_time()-start,rss=resource.getrusage(0).ru_maxrss))
    print(pin,log[-1],checks)
    require(log[-1][1]>.93*log[-1][2] and sum(k==y for q,k,y in checks)>=8)
