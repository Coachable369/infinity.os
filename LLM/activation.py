"""Bounded event activation. Learning is explicit and offline, never a side effect of inference."""
import numpy as np
from narrative import tokens

WIDTH = 32
STEPS = 2
FANOUT = 24

# ------------------------=
# FUNC: evidence
# DESC: Credit only traversed links that distinguish a verified successful option from its foil.
# ------------------=
def evidence(events,examples):
    ids = events.index
    credit = np.zeros(len(events.keys),dtype=np.int32)
    successful = 0
    for kind,p,a,b,target in examples:
        x,y,z = ([ids[w] for w in tokens(t) if w in ids] for t in (p,a,b))
        deflected = set(y)&set(z)
        arcs = []
        for option in (y,z):
            pairs = [(j,i) if kind=='cause' else (i,j) for i in x for j in option
                     if i!=j and j not in deflected]
            if not pairs:
                arcs.append(np.empty(0,dtype=int))
                continue
            keys = np.array([(i<<32)|j for i,j in pairs],dtype='i8')
            where = events.keys.searchsorted(keys).clip(max=len(events.keys)-1)
            arcs.append(where[events.keys[where]==keys])
        good,bad = (arcs if target else arcs[::-1])
        if len(good):
            credit[good] += 1
            credit[bad] -= 1
            successful += 1
    return credit,successful

class Graph:
    # ------------------------=
    # FUNC: __init__
    # DESC: Compile bounded sparse outgoing and incoming rows, with or without relevance suppression.
    # ------------------=
    def __init__(self,events,credit=None,inhibit=True):
        self.index = events.index
        self.inhibit = inhibit
        if credit is not None and (credit.shape!=events.hits.shape or not np.isfinite(credit).all()):
            raise ValueError('invalid reinforcement')
        self.rows = {}
        x,y = events.keys>>32,events.keys&0xffffffff
        n = events.hits.astype(float)
        expected = events.left[x]*events.right[y]/events.total
        quality = np.log1p(n/(1+expected))*n/(n+2) if inhibit else n
        if credit is not None:
            quality *= np.exp(.7*np.tanh(credit/2))
        for rev,(src,dst) in enumerate(((x,y),(y,x))):
            order = np.lexsort((dst,-quality,src))
            sources = src[order]
            start = np.r_[True,sources[1:]!=sources[:-1]]
            rank = np.arange(len(order))-np.maximum.accumulate(np.where(start,np.arange(len(order)),0))
            chosen = rank<FANOUT
            if inhibit:
                chosen &= quality[order]>=.25
            ii = order[chosen]
            slots = rank[chosen]
            neighbors = np.zeros((len(self.index),FANOUT),dtype='i4')
            weight = np.zeros_like(neighbors,dtype='f')
            neighbors[src[ii],slots] = dst[ii]
            weight[src[ii],slots] = quality[ii]
            weight /= weight.sum(1,keepdims=True).clip(1e-8)
            self.rows[rev] = neighbors,weight

    # ------------------------=
    # FUNC: spread
    # DESC: Activate at most 32 concepts per cycle. Avoid cycles and discard weak signals before recurrence.
    # ------------------=
    def spread(self,premise,reverse=False):
        ids = sorted({self.index[w] for w in tokens(premise) if w in self.index})[:WIDTH]
        active = {i:1/len(ids) for i in ids}
        seen = set(ids)
        links,weights = self.rows[reverse]
        states = []
        for _ in range(STEPS):
            if not active:
                states.append({})
                continue
            idx = list(active)
            signal = weights[idx]*np.array(list(active.values()))[:,None]
            targets,ix = np.unique(links[idx].ravel(),return_inverse=True)
            energy = np.bincount(ix.ravel(),weights=signal.ravel())
            floor = .05*energy.max() if self.inhibit else 0.
            chosen = [i for i in np.argsort(-energy,kind='stable') if energy[i]>floor
                      and int(targets[i]) not in seen][:WIDTH]
            active = {int(targets[i]):float(energy[i]) for i in chosen}
            seen.update(active)
            states.append(active)
        return states

    # ------------------------=
    # FUNC: contrast
    # DESC: Score first and second hop evidence without using answer order for propagation.
    # ------------------=
    def contrast(self,kind,p,a,b):
        states = self.spread(p,kind=='cause')
        scores = []
        for text in (a,b):
            ids = [self.index.get(w,-1) for w in tokens(text)]
            support = []
            for state in states:
                signals = [state.get(i,0.) for i in ids]
                support.extend((sum(signals)/max(1,len(ids))**.5,max(signals,default=0.)))
            scores.append(support)
        return np.subtract(*scores)
