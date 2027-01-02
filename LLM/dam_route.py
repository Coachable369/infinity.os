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


# ------------------------=
# FUNC: relations
# DESC: Resolve a bounded set of direct lexical links and explicit opposites in Ariaes's pinned dictionary.
# ------------------=
def relations(term):
    from retrieval import LEX, entry, senses
    ids = senses(term)
    if not ids:
        return None,frozenset(),frozenset()
    _,at = entry(ids[0])
    links = []
    for _ in range(2):
        size = int.from_bytes(LEX[at:at+2],'little')
        at += 2
        links.append(frozenset(int.from_bytes(LEX[i:i+3],'little')
                               for i in range(at,at+3*min(size,256),3)))
        at += size*3
    return ids[0],links[0],links[1]


# ------------------------=
# FUNC: semantic_match
# DESC: Require contextual agreement for all stored terms and veto opposite senses or changed polarity.
# ------------------=
def semantic_match(stored,query,lookup):
    polarity = ('no','not','never')
    if any((t in stored)!=(t in query) for t in polarity):
        return 0.
    if stored==query:
        return 1.
    if len(stored)>len(query):
        return 0.
    # Keep order and adjacency. Only one substitution is supported by this lexical fallback.
    best = 0.
    for start in range(len(query)-len(stored)+1):
        differences = [(a,b) for a,b in zip(stored,query[start:]) if a!=b]
        if not differences:
            return .95
        if len(differences)!=1:
            continue
        a,b = differences[0]
        i,x,anti = lookup(a)
        j,y,opposite = lookup(b)
        if i is None or j is None or j in anti or i in opposite:
            continue
        if j in x or i in y:
            best = max(best,.85 if j in x and i in y else .7)
    return best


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
        self.semantic = {j:tuple(i for i,m in enumerate(row) if m.kind=='semantic')
                         for j,row in grouped.items() if any(m.kind=='semantic' for m in row)}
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
        if not isinstance(terms,(tuple,list)) or not 1<=len(terms)<=32:
            raise ValueError('invalid context')
        return Junctions(self,domain,tuple(terms),cap)


class Junctions:
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep a request-local cache with no persistent updates on activation.
    # ------------------=
    def __init__(self,index,domain,query,cap):
        self.index,self.domain,self.query,self.cap = index,domain,unpack(sketch(query)),cap
        self.terms = query
        self.lexical = {}
        self.cache = {}
        self.trace = []
        self.rows = {}

    # ------------------------=
    # FUNC: lexical_lookup
    # DESC: Keep user vocabulary request-local and bound lookup work independently of journal size.
    # ------------------=
    def lexical_lookup(self,term):
        if term not in self.lexical:
            if len(self.lexical)>=256:
                return None,frozenset(),frozenset()
            self.lexical[term] = relations(term)
        return self.lexical[term]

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
            semantic = self.index.semantic.get(key,())
            if semantic:
                # A less precise association must never outweigh a verified exact binding.
                exact = any(row[i].domain==self.domain and row[i].terms==self.terms for i in semantic)
                for i in semantic:
                    m = row[i]
                    if exact or m.domain!=self.domain:
                        sims[i] = float(m.domain==self.domain and m.terms==self.terms)
                    else:
                        sims[i] = semantic_match(m.terms,self.terms,self.lexical_lookup)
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
