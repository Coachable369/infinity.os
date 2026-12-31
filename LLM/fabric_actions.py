"""Contrastive action pathways. Typed local proposals only, with no authority to perform actions."""
from collections import Counter, defaultdict
import math
import random

import numpy as np

from acf.graph import Edge, Graph
from acf.native import concepts, unit
from verbal import alignment, content


# ------------------------=
# FUNC: tokens
# DESC: Restrict signed association endpoints and training pair counts to a fixed per-utterance budget.
# ------------------=
def tokens(text):
    return tuple(w for w in concepts(text) if w.isalpha())[:12]


# ------------------------=
# FUNC: links
# DESC: Distinguish action-internal co-occurrence from directional goal-to-action relationships.
# ------------------=
def links(goal, action):
    for w in action:
        for u in goal:
            if u != w:
                yield 'c:'+u, 'c:'+w, 'objective'
        for v in action:
            if v < w:
                yield 'c:'+v, 'c:'+w, 'together'


# ------------------------=
# FUNC: fit_graph
# DESC: Learn only from differential evidence, omitting features shared by successful and failed actions.
# ------------------=
def fit_graph(rows):
    counts = defaultdict(Counter)
    priors = Counter()
    for p,a,b,label in rows:
        if label not in (-1,1):
            raise ValueError('unverified class')
        goal,x,y = map(tokens,(p,a,b))
        for side,other,sign in ((x,y,label),(y,x,-label)):
            priors.update({t:sign for t in set(side)-set(other)})
            raw = set(links(goal,side))-set(links(goal,other))
            for key in sorted(raw):
                if key in counts or len(counts)<1000000:
                    counts[key][sign] += 1
    graph = Graph()
    # Low-support arcs are candidates, never evidence for factual recall.
    rank = []
    for key,nums in counts.items():
        w,l = nums[1],nums[-1]
        if w != l:
            rank.append((-abs(w-l)/math.sqrt(w+l+4),key,w,l))
    for _,(src,dst,domain),w,l in sorted(rank):
        if graph.size>=graph.limit:
            break
        if len(graph.rows.get(src,{}))>=48:
            continue
        graph.add(Edge(src,dst,domain,'source',abs(w-l)/(w+l+4),(w+l)/(w+l+4),
                       wins=w,losses=l,visits=w+l,cost=.01))
    prior = {w:count/(abs(count)+10) for w,count in sorted(priors.items(),key=lambda r:(-abs(r[1]),r[0]))[:8192] if count}
    return graph,prior


# ------------------------=
# FUNC: scramble
# DESC: Permute signed credit within each relation while preserving the complete endpoint topology.
# ------------------=
def scramble(graph,seed):
    rows = graph.export()
    rng = random.Random(seed)
    for kind in ('objective','together'):
        group = [r for r in rows if r['domain']==kind]
        values = [(r['wins'],r['losses'],r['visits'],r['strength'],r['confidence']) for r in group]
        rng.shuffle(values)
        for r,stats in zip(group,values,strict=True):
            r['wins'],r['losses'],r['visits'],r['strength'],r['confidence'] = stats
    return Graph.restore(rows)


class Actions:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the already verified resident vocabulary. Isolate learned arcs from user facts.
    # ------------------=
    def __init__(self,lex,graph,prior):
        self.lex,self.graph,self.prior = lex,graph,prior

    # ------------------------=
    # FUNC: evidence
    # DESC: Collect bounded signed paths and normalized semantic alignment, accounting for unseen combinations.
    # ------------------=
    def evidence(self,p,a,b):
        if any(not isinstance(s,str) or not s.strip() or len(s)>1024 for s in (p,a,b)):
            raise ValueError('invalid action goal')
        goal,x,y = map(tokens,(p,a,b))
        src = content(self.lex,p)[:64]
        feats = []
        touched = 0
        for action,side,other in ((a,x,y),(b,y,x)):
            target = content(self.lex,action)[:64]
            changed = sorted(set(side)-set(other))
            paths = set(links(goal,side))-set(links(goal,other))
            values = defaultdict(list)
            for u,v,kind in sorted(paths):
                edge = self.graph.rows.get(u,{}).get((v,kind))
                if edge:
                    values[kind].append(math.copysign(edge.strength,edge.wins-edge.losses))
                    touched += 1
            weights = [self.prior.get(w,0.) for w in changed]
            row = [sum(weights)/math.sqrt(max(1,len(weights)))]
            for kind in ('objective','together'):
                vs = values[kind]
                row.extend((sum(vs), max([0.]+vs)+min([0.]+vs)))
            row.extend(alignment(self.lex,src,target))
            # Do the distinguishing words fit the rest of the action, even when the goal omits them?
            common = content(self.lex,' '.join(sorted(set(side)&set(other))))
            unique = content(self.lex,' '.join(changed))
            row.extend(alignment(self.lex,common,unique))
            row.extend((math.log1p(len(side)), math.log1p(len(changed))))
            if unique:
                row.extend(unit(self.lex.vectors[unique,96:].astype(float).sum(0)))
            else:
                row.extend(np.zeros(200))
            feats.append(np.asarray(row))
        return feats[0]-feats[1],touched

    # ------------------------=
    # FUNC: choose
    # DESC: Select only between supplied alternatives, preserving abstention for indistinguishable proposals.
    # ------------------=
    def choose(self,goal,weights):
        if goal.output!='solution' or len(goal.options)!=2 or goal.constraints or goal.forbidden or goal.examples:
            raise ValueError('requires an unconstrained two-action comparison')
        terms,_ = self.evidence(goal.intent,*goal.options)
        score = float(terms@weights)
        if not math.isfinite(score):
            raise ValueError('nonfinite action score')
        return None if abs(score)<1e-8 else int(score<0)

    # ------------------------=
    # FUNC: load
    # DESC: Load a size-limited data-only head against an independent digest and the current vocabulary identity.
    # ------------------=
    @classmethod
    def load(cls,native,path,pin):
        import hashlib
        import json
        from acf.native import MODEL
        with path.open('rb') as f:
            data = f.read(8388609)
        if len(data)>8388608 or hashlib.sha256(data).hexdigest()!=pin:
            raise ValueError('invalid action checkpoint')
        payload = json.loads(data)
        if payload['format']!=1 or payload['model']!=MODEL['model'] or payload['bank']!=MODEL['bank']:
            raise ValueError('unpaired action checkpoint')
        graph = Graph.restore(payload['graph'])
        if any(e.origin!='source' or e.domain not in ('objective','together') or
               not e.src.startswith('c:') or not e.dst.startswith('c:') or e.wins+e.losses!=e.visits
               for row in graph.rows.values() for e in row.values()):
            raise ValueError('invalid action edges')
        prior = payload['prior']
        if not isinstance(prior,dict) or len(prior)>8192 or any(
                not w.isascii() or not w.isalpha() or len(w)>32 or type(v) not in (float,int) or not -1<=v<=1
                for w,v in prior.items()):
            raise ValueError('invalid action vocabulary')
        weights = np.asarray(payload['weights'],dtype=float)
        if weights.shape!=(231,) or not np.isfinite(weights).all():
            raise ValueError('invalid action readout')
        return cls(native.lex,graph,prior),weights
