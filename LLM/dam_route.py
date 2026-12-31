"""Soft, bounded, local routing over immutable, authenticated DAM generations."""
from collections import defaultdict
import numpy as np

from acf.graph import Edge, TOKEN
from acf.native import concepts
from dam import point, sketch, DIM


# ------------------------=
# FUNC: unpack
# DESC: Decode a signed context sketch for cosine similarity only, separate from specialist activations.
# ------------------=
def unpack(encoded):
    v = np.frombuffer(bytes.fromhex(encoded),dtype='i1').astype('f')
    if len(v)!=DIM or not np.any(v):
        raise ValueError('empty context')
    return v/np.linalg.norm(v)


class Index:
    # ------------------------=
    # FUNC: __init__
    # DESC: Materialize compact per-junction matrices once per profile version with no shared global cache.
    # ------------------=
    def __init__(self,store):
        self.store = store
        self.rev,self.tick,items = store.snapshot()
        grouped = defaultdict(list)
        for item in items:
            if not item.contested:
                grouped[item.junction].append(item)
        self.rows = {j:(tuple(row),np.stack([unpack(m.embedding) for m in row])) for j,row in grouped.items()}

    # ------------------------=
    # FUNC: check
    # DESC: Invalidate an active view immediately after a commit, rollback or sign-out.
    # ------------------=
    def check(self):
        if self.store.db is None:
            raise PermissionError('closed profile')
        rev, = self.store.db.execute('SELECT max(rev) FROM memory WHERE ns=?',(self.store.space,)).fetchone()
        if (rev or 0)!=self.rev:
            raise ValueError('refresh profile')

    # ------------------------=
    # FUNC: query
    # DESC: Bind one context to a bounded trace. Suppress unrelated matches and cross-domain private episodes.
    # ------------------=
    def query(self,domain,terms,cap=48):
        self.check()
        if not TOKEN.fullmatch(domain) or not 1<=cap<=512:
            raise ValueError('bad query')
        return Junctions(self,domain,unpack(sketch(terms)),cap)


class Junctions:
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep a request-local cache with no persistent updates on activation.
    # ------------------=
    def __init__(self,index,domain,query,cap):
        self.index,self.domain,self.query,self.cap = index,domain,query,cap
        self.cache = {}
        self.trace = []
        self.rows = {}

    # ------------------------=
    # FUNC: biases
    # DESC: Retrieve nearest signed decisions at this exact junction and discount transferable evidence.
    # ------------------=
    def biases(self,key):
        self.index.check()
        point(key)
        if key in self.cache:
            return self.cache[key].copy()
        if len(self.cache)>=self.cap:
            return {}
        scores = defaultdict(float)
        if key in self.index.rows:
            row,matrix = self.index.rows[key]
            sims = np.einsum('ij,j->i',matrix,self.query)
            active = np.flatnonzero(sims>=.38)
            accepted = 0
            for i in active[np.argsort(-sims[active],kind="stable")]:
                m = row[i]
                cross = m.domain!=self.domain
                if cross and (m.kind in ('episodic','semantic') or sims[i]<.68):
                    continue
                value = m.strength*float(sims[i])**2*(.35 if cross else 1.)
                if not value:
                    continue
                scores[m.decision] += value
                self.trace.append(dict(at=key,to=m.decision,credit=value,visits=m.wins+m.losses,
                                       kind=m.kind,transfer=cross,origin=m.origin))
                accepted += 1
                if accepted>=8:
                    break
        self.cache[key] = {k:max(-1.,min(1.,v)) for k,v in scores.items()}
        return self.cache[key].copy()

    # ------------------------=
    # FUNC: links
    # DESC: Supply transient candidate activations at each ACF expansion, never factual proof or a command.
    # ------------------=
    def links(self,key,domain):
        if domain!=self.domain or key.startswith('m:'):
            return []
        scores = self.biases(key)
        return [Edge(key,k,domain,'source',min(1.,v*2),.85,cost=.02)
                for k,v in sorted(scores.items(),key=lambda item:(-item[1],item[0]))
                if v>.02 and k.startswith(('c:','s:','r:'))][:6]


# ------------------------=
# FUNC: activated
# DESC: Attach a per-request graph to the original beam search. Recall always uses the existing proof policy.
# ------------------=
def activated(fabric,goal,index,context=None,**kwargs):
    if goal.output=='recall' or not concepts(goal.intent):
        return fabric.decide(goal,context=context,**kwargs)
    q = index.query(goal.domain,concepts(goal.intent))
    result = fabric.decide(goal,profile=q,context=context,**kwargs)
    index.check()
    result.stats.update(junctions=len(q.cache),memories=q.trace,revision=index.rev)
    return result
