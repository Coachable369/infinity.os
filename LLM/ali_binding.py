"""Factorized sparse word, character and phrase features for directed role binding."""
from collections import Counter
from functools import lru_cache
import hashlib,json,re
import numpy as np
from ali_vocab import variants
from versions import ROOT

DIM=8192
CLOSED=set('a an the has had have been was were is are do did does very much far at that by of than as to from with their its on it for some or and in more less'.split())

@lru_cache(maxsize=4096)
# ------------------------=
# FUNC: index
# DESC: Reproduce a bounded, process-independent embedding coordinate.
# ------------------=
def index(feature):
    return int.from_bytes(hashlib.blake2s(feature.encode(),digest_size=4).digest(),'little')%DIM

# ------------------------=
# FUNC: features
# DESC: Retain both lexical direction markers and compositional order independently of entity names.
# ------------------=
def features(span,mode='all'):
    words=re.findall('[a-z]+',span.lower())
    if len(span)>480 or not 1<=len(words)<=16:
        raise ValueError('predicate span budget')
    bag=Counter()
    for i,w in enumerate(words):
        if mode!='char':
            bag[index('w'+w)]+=1.6 if w not in CLOSED else .4
            if mode=='all':
                for stem in variants(w):
                    bag[index('m'+stem)]+=1.
                if i:
                    bag[index('p'+words[i-1]+'_'+w)]+=1.1
        if mode!='word':
            s='^'+w+'$'
            for n in (3,4):
                for j in range(len(s)-n+1):
                    bag[index('c'+s[j:j+n])]+=.32
    ids=np.array(list(bag),dtype=int)
    v=np.asarray(list(bag.values()),dtype='f')
    return ids,v/max(1.,np.linalg.norm(v))

class Binding:
    # ------------------------=
    # FUNC: __init__
    # DESC: Load only pinned flat numerical arrays and typed class names.
    # ------------------=
    def __init__(self,data):
        self.labels=data['labels']
        self.mode=data['mode']
        self.support=set(data['support'])
        self.table=np.frombuffer(bytes.fromhex(data['weights']),dtype='<f4').reshape(DIM,len(self.labels))
        if not np.isfinite(self.table).all():
            raise ValueError('invalid binding')

    # ------------------------=
    # FUNC: rank
    # DESC: Refuse blind extrapolation from function words and resolve signed roles before graph construction.
    # ------------------=
    def rank(self,span):
        w=span.lower().split()
        if not any(t in self.support for s in w if s not in CLOSED for t in variants(s)):
            return []
        ids,v=features(span,self.mode)
        z=v@self.table[ids]
        p=np.exp(z-z.max())
        p/=p.sum()
        ranked=[(self.labels[i],float(p[i])) for i in np.argsort(-p)[:3]]
        if ranked[0][1]<.51 or ranked[0][1]-ranked[1][1]<.22:
            return []
        return ranked

# ------------------------=
# FUNC: read_model
# DESC: Enforce identity and byte quota before loading an experimental reader.
# ------------------=
def read_model(path,pin):
    if path.stat().st_size>4194304:
        raise ValueError('binding size')
    raw=path.read_bytes()
    if hashlib.sha256(raw).hexdigest()!=pin:
        raise ValueError('untrusted binding')
    return Binding(json.loads(raw))
