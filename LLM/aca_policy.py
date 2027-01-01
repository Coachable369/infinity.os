"""CPU reliability estimator. Features describe graphs and corroboration, never an answer option."""
import hashlib,json,math
import numpy as np
from aca_graph import SOURCES,equivalent

# ------------------------=
# FUNC: vector
# DESC: Describe proof, evidence, agreement, structural consistency and estimated execution work.
# ------------------=
def vector(c,others):
    sc=c.discourse.scene
    q=sc.query
    direct=bool(q and any(q.kind==e.kind and {q.source,q.target}=={e.source,e.target} for e in sc.edges))
    kind=bool(q and any(q.kind==e.kind for e in sc.edges))
    fit=sum(e.score for e in sc.edges)/max(1,len(sc.edges))
    same=sum(equivalent(c,b) for b in others)/len(others)
    proof=sum(bool(c.result.evidence) and c.result.evidence==b.result.evidence for b in others)/len(others)
    roles=sum(bool(q and q==b.discourse.scene.query) for b in others)/len(others)
    base=[1.,float(c.viable),c.confidence,fit,same,proof,roles,direct,kind,
          bool(c.result.evidence),bool(c.discourse.refs),bool(c.hits),bool(q and q.negative),
          bool(q and q.requires),min(1,len(sc.edges)/4),min(1,len(c.discourse.mentions)/5),
          c.result.state=='insufficient',c.result.state=='refuted',bool(c.discourse.unresolved),
          bool(sc.gaps),bool(sc.samples),bool(q and q.kind in ('before','left','above','inside','heavier','faster'))]
    row=np.array(base,dtype=float)
    return np.concatenate([row,*[row*(name==c.source) for name in SOURCES]])

# ------------------------=
# FUNC: predict
# DESC: Convert logits to bounded reliability scores.
# ------------------=
def predict(w,x):
    return 1/(1+np.exp(-np.clip(x@w,-20,20)))

# ------------------------=
# FUNC: calibrate
# DESC: Interpolate monotone validation estimates between neighboring buckets.
# ------------------=
def calibrate(p,curve):
    return float(np.interp(p,np.arange(10)/10+.05,curve))

class Policy:
    # ------------------------=
    # FUNC: __init__
    # DESC: Verify the experiment identity before decoding any numerical parameters.
    # ------------------=
    def __init__(self,artifact,pin):
        raw=artifact.read_bytes()
        if len(raw)>32768 or hashlib.sha256(raw).hexdigest()!=pin:
            raise ValueError('untrusted arbitration fit')
        data=json.loads(raw)
        self.weights=np.asarray(data['weights'])
        self.curve=data['curve']
        if self.weights.shape!=(132,) or len(self.curve)!=10 or not np.isfinite(self.weights).all():
            raise ValueError('bad policy dimensions')

    # ------------------------=
    # FUNC: rank
    # DESC: Keep control policies separate and gate scores on independently verified structures.
    # ------------------=
    def rank(self,pool,mode='ACA',memory=None):
        votes=[]
        for c in pool:
            raw=float(predict(self.weights,vector(c,pool)))
            p=calibrate(raw,self.curve)
            credit=memory.credit(c) if memory else 0.
            work=(len(c.discourse.scene.edges)+len(c.discourse.mentions)+c.lookups)/1000
            if mode=='rules':
                utility=float(bool(c.result.evidence))+.05*len(c.result.evidence)-work
            elif mode=='confidence':
                utility=c.confidence
            elif mode=='random':
                utility=int.from_bytes(hashlib.blake2s(repr((62471,c.source,c.discourse.scene.spans)).encode(),digest_size=4).digest(),'little')/2**32
            else:
                utility=.75*p+.25*raw+credit-work
            votes.append(dict(source=c.source,probability=p,utility=utility,credit=credit,
                         accepted=c.viable,reason='eligible' if c.viable else 'failed_validation'))
        legal=[i for i,t in enumerate(votes) if t['accepted']]
        if mode in SOURCES:
            legal=[i for i in legal if pool[i].source==mode]
        legal.sort(key=lambda i:-votes[i]['utility'])
        if not legal:
            return None,votes,'no_valid_graph'
        winner=legal[0]
        first=pool[winner]
        if mode not in (*SOURCES,'random','rules','confidence'):
            for j in legal[1:]:
                other=pool[j]
                if (first.result.value is not None and other.result.value is not None and
                    first.result.value!=other.result.value and
                    votes[winner]['utility']-votes[j]['utility']<.035):
                    return None,votes,'unresolved_disagreement'
        return winner,votes,'selected'
