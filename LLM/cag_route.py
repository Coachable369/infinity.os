"""Opt-in research adapter. Existing reader, graph, signed journal and CPP bank stay immutable."""
from dataclasses import replace
import re
from cag_ground import decide,status
from dam_route import Index,Junctions,activated,semantic_match
from dam import point
from guarded import recover,LIMITS


class GroundedIndex(Index):
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind a read-only concept model to one authenticated journal generation.
    # ------------------=
    def __init__(self,store,model,mode='full'):
        super().__init__(store)
        if mode not in ('full','ranked','dictionary','strict'):
            raise ValueError('invalid lexical mode')
        self.model,self.mode = model,mode
        rev,_,records = store.snapshot()
        if rev!=self.rev:
            raise ValueError('refresh profile')
        self.blocked = {(r.junction,r.domain,r.terms) for r in records
                        if r.contested and r.kind=='semantic' and r.origin=='verified' and not r.source}

    # ------------------------=
    # FUNC: check
    # DESC: Delegate the signed frozen reader's lifetime check. Private journals retain native revision checks.
    # ------------------=
    def check(self):
        if isinstance(self.store,Index):
            self.store.check()
            if self.store.rev!=self.rev:
                raise ValueError('refresh frozen profile')
            return
        super().check()

    # ------------------------=
    # FUNC: query
    # DESC: Preserve base validation and activation limits on experimental queries.
    # ------------------=
    def query(self,domain,terms,cap=48):
        base = super().query(domain,terms,cap)
        return GroundedQuery(self,domain,base.terms,cap)


class GroundedQuery(Junctions):
    # ------------------------=
    # FUNC: affinity
    # DESC: Require a single local substitution and refuse reversals, changed polarity or conflicting senses.
    # ------------------=
    def affinity(self,terms):
        if len(terms)>len(self.terms) or any((w in terms)!=(w in self.terms) for w in ('no','not','never','without')):
            return 0.
        model = self.index.model
        best = 0.
        for start in range(len(self.terms)-len(terms)+1):
            diff = [(a,b) for a,b in zip(terms,self.terms[start:]) if a!=b]
            if not diff:
                return .99
            if len(diff)!=1:
                continue
            a,b = diff[0]
            left,right = model.senses.get(a,()),model.senses.get(b,())
            shared = set(left).intersection(right)
            adjective = any(x%4==2 for x in left) and any(x%4==2 for x in right)
            if not shared and not adjective:
                continue
            x = model.features(a,b)
            if x[2]:
                continue
            if self.index.mode=='dictionary':
                score = float(bool(shared))
            elif shared:
                score = model.compare(a,b)*(.85+.14*x[6])
            else:
                # The compact table also records WordNet adjective satellite links.
                score = .65 if x[3] and adjective else 0.
            best = max(best,score)
        return best

    # ------------------------=
    # FUNC: clarify
    # DESC: Expose ambiguity to the calling assistant without disclosing private alternatives.
    # ------------------=
    def clarify(self,key):
        self.biases(key)
        return 'Which meaning do you intend?' if key in getattr(self,'ambiguity',()) else None

    # ------------------------=
    # FUNC: biases
    # DESC: Preserve nonsemantic evidence, negative credits and exact bindings. Limit lexical expansion per decision.
    # ------------------=
    def biases(self,key):
        self.index.check()
        point(key)
        if key in self.cache or key not in self.index.semantic or len(self.cache)>=self.cap:
            return super().biases(key)
        row,_ = self.index.rows[key]
        if (key,self.domain,self.terms) in self.index.blocked and not any(
                m.kind=='semantic' and m.terms==self.terms and m.domain==self.domain and not m.source for m in row):
            self.cache[key] = {}
            return {}
        if any(m.kind=='semantic' and m.terms==self.terms and m.domain==self.domain for m in row):
            return super().biases(key)
        start = len(self.trace)
        # A private view prevents base lexical matches from leaking into a vetoed decision.
        grouped = {}
        for i in self.index.semantic[key][:256]:
            m = row[i]
            if m.domain==self.domain and m.origin=='verified':
                score = self.affinity(m.terms)
                if score:
                    grouped.setdefault(m.terms,(score,[]))[1].append(m)
        order = sorted(grouped.values(),key=lambda pair:-pair[0])
        base = {}
        if len(row)>len(self.index.semantic[key]):
            from copy import copy
            filtered = copy(self.index)
            ids = [i for i,m in enumerate(row) if m.kind!='semantic']
            filtered.rows = {key:(tuple(row[i] for i in ids),self.index.rows[key][1][ids])}
            filtered.semantic = {}
            q = Junctions(filtered,self.domain,self.terms,1)
            base = q.biases(key)
            self.trace.extend(q.trace)
        # Unresolved competing meanings require a new contextual cue, not a forced ranking.
        self.ambiguity = getattr(self,'ambiguity',set())
        # Respect a mutual primary sense only when competitors are below half the rank support.
        if len(order)>1 and self.index.mode in ('full','strict') and order[0][0]>.98 and order[1][0]<.92:
            order = order[:1]
        if self.index.mode=='full' and order:
            best,records = order[0]
            support = semantic_match(records[0].terms,self.terms,self.lexical_lookup)
            if len(order)>1 and best>order[1][0]+1e-6 and support>=.7 and order[1][0]<.94:
                order = order[:1]
            elif len(order)==1 and not support and best<.88:
                order = []
                self.ambiguity.add(key)
        if len(order)>1 and self.index.mode=='ranked' and order[0][0]>order[1][0]+1e-6:
            order = order[:1]
        if len(order)>1:
            self.ambiguity.add(key)
        if len(order)==1:
            score,memories = order[0]
            for m in memories[:8-(len(self.trace)-start)]:
                value = m.strength*score**2
                if value:
                    base[m.decision] = max(-1.,min(1.,base.get(m.decision,0.)+value))
                    self.trace.append(dict(at=key,to=m.decision,credit=value,visits=m.wins+m.losses,
                                           kind=m.kind,transfer=False,origin=m.origin,affinity=score))
        self.cache[key] = base
        return base.copy()


class CuePrior:
    # ------------------------=
    # FUNC: __init__
    # DESC: Resolve a bounded set of unfamiliar hints once per request against the frozen pathway vocabulary.
    # ------------------=
    def __init__(self,prior,model,cues):
        self.prior = prior
        known = sorted(set(c for c,_,_ in prior.weights)-{'global'})[:128]
        self.mapping = {}
        for term in cues:
            if term not in known:
                matches = [k for k in known if model.compare(k,term)>.9]
                if len(matches)==1:
                    self.mapping[term] = matches[0]

    # ------------------------=
    # FUNC: weight
    # DESC: Discount inferred cues and never change CPP weights or override exact demonstrations.
    # ------------------=
    def weight(self,cues,prev,op):
        mapped = tuple(self.mapping.get(c,c) for c in cues)
        return .25*self.prior.weight(cues,prev,op)+.75*self.prior.weight(mapped,prev,op)


class Reader:
    # ------------------------=
    # FUNC: __init__
    # DESC: Independently gate concept retrieval, CPP cue transfer, bridge selection and structural voting.
    # ------------------=
    def __init__(self,base,model,*,semantic=False,cpp=False,bridges=False,structure='off'):
        if structure not in ('off','metric','symbolic','full'):
            raise ValueError('invalid variant')
        self.base,self.model = base,model
        self.semantic,self.cpp,self.bridges,self.structure = semantic,cpp,bridges,structure
        self.index = (GroundedIndex(base.index.store,model) if semantic and base.index else base.index)
        self.counts = dict(structure=0,semantic=0)

    # ------------------------=
    # FUNC: activate
    # DESC: Route supported causal goals only when the directed relation belongs to the anchored intent.
    # ------------------=
    def activate(self,goal,frame=None,observed=(),absent=(),**kw):
        if self.bridges and goal.output=='choice' and frame and status(frame,observed,absent)=='valid':
            terms = set(re.findall('[a-z]+',goal.intent.lower()))
            if any(r=='causes' and {a,b}<=terms for a,r,b in frame.relations):
                goal = replace(goal,output='effect')
        if self.index:
            return activated(self.base.fabric,goal,self.index,**kw)
        return self.base.fabric.decide(goal,**kw)

    # ------------------------=
    # FUNC: reason
    # DESC: Keep successful base programs and offer aligned cues only to bounded recovery.
    # ------------------=
    def reason(self,task,budget=LIMITS):
        prior = self.base.prior
        if self.cpp and prior:
            prior = CuePrior(prior,self.model,task.cues)
        return recover(task,self.index,prior,budget)

    # ------------------------=
    # FUNC: batch
    # DESC: Apply independent verification to supported questions and preserve all unsupported margins.
    # ------------------=
    def batch(self,prompts):
        values = list(self.base.batch(prompts))
        for i,q in enumerate(prompts):
            if self.structure!='off':
                vote = decide(q,None if self.structure=='symbolic' else self.model,self.structure)
                if vote:
                    if vote*values[i]<=0:
                        values[i] = float(vote)
                    self.counts['structure'] += 1
                    continue
            if self.semantic:
                pair = re.fullmatch(r'are ([a-z]+) and ([a-z]+) similar in meaning\? a\) (yes|no) b\) (yes|no)\.(?: answer a or b\.)?',q.lower())
                if pair and pair[3]!=pair[4]:
                    a,b = pair[1],pair[2]
                    x = self.model.features(a,b)
                    if x[2] or self.model.compare(a,b)>.95:
                        direction = 1. if (pair[3]=='yes')==(not x[2]) else -1.
                        if direction*values[i]<=0:
                            values[i] = direction
                        self.counts['semantic'] += 1
        return values
