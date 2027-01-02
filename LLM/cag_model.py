"""Private CPU research model. No optimizer, benchmark data, authority or writable store at inference."""
from collections import defaultdict
from dataclasses import replace
import hashlib
import json
import math
from pathlib import Path
import re
import zipfile
import numpy as np

from cag import Frame,DIM
from versions import ROOT
from dam import PAIR
from retrieval import LEX,entry,senses

SOURCE = ROOT.parent/'build/ariaes/wordnet.zip'
WORDNET = 'cbda5ea6eef7f36a97a43d4a75f85e07fccbb4f23657d27b4ccbc93e2646ab59'
MODEL_FORMAT = 'orbit.cag/0.1'


# ------------------------=
# FUNC: probability
# DESC: Bound the logits from an independently trained readout.
# ------------------=
def probability(x,w):
    return 1/(1+np.exp(-np.clip(np.asarray(x)@w,-35,35)))


# ------------------------=
# FUNC: distribution
# DESC: Index full synset membership rather than treating all nearby words as interchangeable.
# ------------------=
def distribution():
    if hashlib.sha256(SOURCE.read_bytes()).hexdigest()!=WORDNET:
        raise ValueError('changed dictionary')
    index = defaultdict(list)
    with zipfile.ZipFile(SOURCE) as z:
        for pos,kind in enumerate(('noun','verb','adj','adv')):
            for line in z.open('wordnet/index.'+kind):
                if line.startswith(b' '):
                    continue
                fields = line.split()
                word = fields[0].decode('ascii')
                if word.isalpha() and len(word)<=32:
                    index[word].extend((int(v)<<2)|pos for v in fields[-int(fields[2]):])
    return {k:tuple(v) for k,v in index.items()}


# ------------------------=
# FUNC: links
# DESC: Read opposition and class links from the existing local relationship table.
# ------------------=
def links(word):
    ids = senses(word)
    if not ids:
        return None,(),(),()
    _,at = entry(ids[0])
    groups = []
    for _ in range(3):
        size = int.from_bytes(LEX[at:at+2],'little')
        at += 2
        groups.append(tuple(int.from_bytes(LEX[j:j+3],'little') for j in range(at,at+min(256,size)*3,3)))
        at += size*3
    return ids[0],*groups


class Lexical:
    # ------------------------=
    # FUNC: __init__
    # DESC: Load immutable public lexical information only. No personal inputs are cached globally.
    # ------------------=
    def __init__(self):
        self.senses = distribution()
        self.cache = {}

    # ------------------------=
    # FUNC: lookup
    # DESC: Cache dictionary records by public word form with a strict entry bound.
    # ------------------=
    def lookup(self,word):
        if word not in self.senses:
            return None,(),(),()
        if word not in self.cache:
            if len(self.cache)>=4096:
                self.cache.clear()
            self.cache[word] = links(word)
        return self.cache[word]

    # ------------------------=
    # FUNC: features
    # DESC: Compare direct senses, opposition, hierarchy and ambiguity independently of word identifiers.
    # ------------------=
    def features(self,a,b):
        left,right = self.senses.get(a,()),self.senses.get(b,())
        i,x,neg,h = self.lookup(a)
        j,y,opp,k = self.lookup(b)
        shared = set(left).intersection(right)
        rank = max((2/(2+left.index(s)+right.index(s)) for s in shared),default=0.)
        return np.array([1.,bool(shared),j in neg or i in opp,j in x or i in y,
                         j in h or i in k,len(set(x).intersection(y))/max(1,len(x)+len(y)),
                         rank,math.log1p(len(shared)),math.log1p(len(left)*len(right)),
                         bool(set(h).intersection(k))],dtype=float)

    # ------------------------=
    # FUNC: frame
    # DESC: Keep conservative dictionary classes and ambiguous sense identities separate.
    # ------------------=
    def frame(self,word):
        ids = self.senses.get(word,())
        _,_,_,parents = self.lookup(word)
        names = tuple(entry(v)[0].decode() for v in parents[:16])
        return Frame(word,properties=tuple('sense'+str(i) for i in ids[:32]),
                     ancestors=tuple(w for w in names if re.fullmatch('[a-z]{1,32}',w)),
                     provenance='wordnet',confidence=1/max(1,len(ids)) if ids else 0.)


class Model(Lexical):
    # ------------------------=
    # FUNC: __init__
    # DESC: Reject unpinned, oversized or nonfinite weights before constructing the CPU reader.
    # ------------------=
    def __init__(self,path,pin):
        with Path(path).open('rb') as stream:
            blob = stream.read(32769)
        if len(blob)>32768 or hashlib.sha256(blob).hexdigest()!=pin:
            raise ValueError('invalid CAG digest')
        doc = json.loads(blob)
        if doc['format']!=MODEL_FORMAT or doc['pair']!=list(PAIR) or doc['source']!=WORDNET:
            raise ValueError('incompatible CAG')
        for key,n in [('lexical',10),('metric',DIM),('structural',6)]:
            a = np.array(doc[key],dtype=float)
            if a.shape!=(n,) or not np.isfinite(a).all() or np.abs(a).max()>100:
                raise ValueError('invalid readout')
            a.setflags(write=False)
            setattr(self,key,a)
        super().__init__()

    # ------------------------=
    # FUNC: compare
    # DESC: Use lexical equivalence as a possible interpretation, veto opposites and separate near neighbors.
    # ------------------=
    def compare(self,a,b):
        if a==b:
            return 1.
        features = self.features(a,b)
        if features[2] or not features[1]:
            return 0.
        return float(probability(features,self.lexical))


# ------------------------=
# FUNC: structural_features
# DESC: Contrast role-preserving structure against misleading lexical and property overlap.
# ------------------=
def structural_features(a,b,metric):
    x,y = a.encode(metric),b.encode(metric)
    return np.array([1.,x[:32]@y[:32],x[32:64]@y[32:64],x[64:96]@y[64:96],
                     x[96:]@y[96:],np.linalg.norm(x[96:]-y[96:])],dtype=float)


# ------------------------=
# FUNC: load
# DESC: Enable only the pinned experimental readout by explicit request.
# ------------------=
def load():
    return Model(ROOT/'cag16.json','8da48b51e6c78d720185857354916189666abe59af9c362b7a8c725c595b5337')
