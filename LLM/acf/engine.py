"""Goal-directed, non-executing decisions. Retrieved identifiers never enter a prompt."""
from dataclasses import dataclass,field
from collections import defaultdict
import math
import time
import numpy as np
from .graph import Budget,Meter,Graph,Edge,TOKEN
from .native import concepts,unit,sources,source_graph
from .bridges import Bridges
from .search import activate

MODES = ('static','associative','bridges','dynamic','goal','experience','full','random','fixed')

@dataclass(frozen=True)
class Goal:
    intent: str
    options: tuple
    output: str = 'choice'
    domain: str = 'any'
    constraints: tuple = ()
    forbidden: tuple = ()
    unresolved: tuple = ()
    examples: tuple = ()

    # ------------------------=
    # FUNC: __post_init__
    # DESC: Validate request fields separately from any retrieved evidence.
    # ------------------=
    def __post_init__(self):
        if self.output not in ('choice','analogy','cause','effect','solution','recall','explore'):
            raise ValueError('unsupported goal')
        if not TOKEN.fullmatch(self.domain) or not self.intent.strip() or len(self.intent)>1024:
            raise ValueError('bad objective')
        for items in (self.options,self.constraints,self.forbidden,self.unresolved):
            if type(items)!=tuple or len(items)>12 or any(not isinstance(w,str) or not 0<len(w)<=512 for w in items):
                raise ValueError('invalid objective fields')
        if type(self.examples)!=tuple or len(self.examples)>8 or any(len(pair)!=2 or any(not isinstance(t,str) or not 0<len(t)<=256 for t in pair)
                                       for pair in self.examples):
            raise ValueError('invalid demonstrations')
        if len(self.options)<2 and self.output!='explore':
            raise ValueError('alternatives required')

@dataclass
class Anchor:
    goal: Goal
    discoveries: list = field(default_factory=list)
    rejected: list = field(default_factory=list)
    hypotheses: list = field(default_factory=list)
    confidence: float = 0.
    contradiction: bool = False
    gaps: list = field(default_factory=list)
    unresolved: list = field(default_factory=list)
    revisions: int = 0
    failures: int = 0

@dataclass
class Answer:
    index: object
    scores: tuple
    anchor: Anchor
    trace: list
    stats: dict

    # ------------------------=
    # FUNC: response
    # DESC: Render only caller-supplied alternatives or a clarification, never retrieved commands.
    # ------------------=
    def response(self):
        if self.index is not None:
            return self.anchor.goal.options[self.index]
        if self.anchor.contradiction:
            return 'The evidence conflicts. Which source should take precedence?'
        if self.anchor.goal.output=='explore' and self.anchor.discoveries:
            return 'Related concepts: '+', '.join(self.anchor.discoveries[:6])
        return 'I need more evidence. Which constraint or observation should I use?'

class Fabric:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind read-only native resources, a sparse source graph and independently versioned bridges.
    # ------------------=
    def __init__(self,native):
        self.native = native
        self.source = source_graph(native,sources())
        self.maps = Bridges()
        self.names = sorted(k for k in self.source.rows if k.startswith('c:'))
        self.vectors = np.stack([native.semantic(k[2:]) for k in self.names])
        self.random = Graph()
        rng = np.random.default_rng(813)
        for row in self.source.rows.values():
            for e in row.values():
                if e.dst.startswith('c:'):
                    target = self.names[int(rng.integers(len(self.names)))]
                    if target!=e.src and (target,e.domain) not in self.random.rows.get(e.src,{}):
                        self.random.add(Edge(e.src,target,e.domain,e.origin,e.strength,e.confidence,cost=e.cost))

    # ------------------------=
    # FUNC: decide
    # DESC: Score support for constrained alternatives and retain the best earlier branch on dead ends.
    # ------------------=
    def decide(self,goal,*,mode='full',budget=Budget(),context=None,profile=None,prior=None):
        if mode not in MODES:
            raise ValueError('unknown mode')
        meter = Meter(budget)
        anchor = Anchor(goal,unresolved=list(goal.unresolved))
        native = self.native
        labels = [set(concepts(o)) for o in goal.options]
        excluded = set().union(*(set(concepts(c)) for c in goal.forbidden))
        required = [set(concepts(c)) for c in goal.constraints]
        valid = [i for i,w in enumerate(labels) if not w&excluded and all(c<=w for c in required)]
        choices = list(goal.options)
        n = len(choices)
        scores = np.zeros(n)
        trace = []
        use_bridges = mode in ('bridges','full')
        anchored = mode in ('goal','full','experience')
        personal = mode in ('experience','full') and profile is not None
        evidence = defaultdict(float)
        proofs = set()
        best = None
        projections = []
        if not meter.allow(4096+n*2048):
            return Answer(None,(),anchor,trace,meter.report())
        q = native.semantic(goal.intent)
        vs = np.stack([native.semantic(t) for t in choices]) if n else np.empty((0,200))
        if goal.examples:
            # Translation of relations within the same lexical space. Each example is local to this request.
            shifts = [native.semantic(b)-native.semantic(a) for a,b in goal.examples]
            q = unit(q+np.mean(shifts,axis=0))
        if prior is not None:
            if len(prior)!=n or not np.isfinite(prior).all():
                raise ValueError('invalid prior')
            scores[:] = prior
        elif goal.output!='recall':
            scores[:] = vs@q
        if goal.output=='recall' and context is None and not personal:
            meter.stop = 'missing evidence'
        if not valid and n:
            meter.stop = 'constraints'
        if prior is not None and n==2 and abs(scores[0]-scores[1])>=1.5:
            meter.stop = 'confident prior'
        if n and len(set(map(frozenset,labels)))<n:
            anchor.contradiction = True
            meter.stop = 'indistinguishable'
        if use_bridges and not meter.stop and goal.output!='recall':
            kind = 'causal' if goal.output in ('cause','effect') else 'analogy'
            z = self.maps.project(kind,q,meter,goal.output=='cause')
            if z is not None:
                projections.append((kind,z))
                scores += (.08 if kind=='causal' else .16)*(vs@z)

        # ------------------------=
        # FUNC: propose
        # DESC: Translate actual residuals into lexical hypotheses and emit new concept activations.
        # ------------------=
        def propose(y,counter):
            z = self.maps.project('representation',unit(y),counter)
            if z is None:
                return []
            projections.append(('representation',z))
            similarity = self.vectors@z
            return [(self.names[i],float(similarity[i]),'representation')
                    for i in np.argsort(-similarity,kind='stable')[:3] if similarity[i]>.2]

        # ------------------------=
        # FUNC: evaluate
        # DESC: Reject forbidden branches, separate proof from association and reconsider a leading alternative.
        # ------------------=
        def evaluate(step,counter):
            nonlocal best
            key = step.path[-1]
            if not key.startswith('c:'):
                return 0.
            term = key[2:]
            if term in excluded and anchored:
                step.decision = 'abandon'
                anchor.rejected.append(key)
                anchor.failures += 1
                return 0.
            if len(step.path)==1:
                return 0.
            matched = [i for i in valid if term in labels[i]]
            related = float(native.semantic(term)@q)
            if anchored and not matched and related<=0 and step.origin in ('source','representation'):
                step.decision = 'abandon'
                anchor.rejected.append(key)
                anchor.failures += 1
                return 0.
            if related>.15 or matched:
                anchor.discoveries.append(term)
            for i in matched:
                confirmed = step.verified
                if confirmed:
                    proofs.add(i)
                contribution = step.signal*(1. if confirmed else .12)/math.sqrt(len(labels[i]))
                evidence[i] = max(evidence[i],contribution)
                step.usefulness = max(step.usefulness,contribution)
                leader = max(evidence,key=evidence.get)
                if leader!=best:
                    anchor.revisions += int(best is not None)
                    best = leader
                    anchor.hypotheses.append(leader)
                if confirmed and len(step.path)==2 and goal.output=='recall':
                    step.decision = 'verified candidate'
            return step.usefulness

        if personal and goal.output=='recall' and not meter.stop:
            bindings = [(w,e) for w in concepts(goal.intent) for e in profile.links('m:'+w,goal.domain)
                        if e.domain==goal.domain and e.dst.startswith('c:') and e.origin in ('verified','external','correction')]
            if len(bindings)==1 and context is None:
                from .search import Step
                w,e = bindings[0]
                trace = [Step(('m:'+w,e.dst),e.strength,None,e.origin)]
                evaluate(trace[0],meter)
                meter.activations = meter.depth = meter.cycles = 1
                meter.stop = 'unmatched fact'
                if proofs:
                    meter.stop = 'verified recall'
        graphs = []
        if mode not in ('static','bridges'):
            if personal:
                graphs.append(profile)
            if context is not None:
                graphs.append(context)
            graphs.append(self.random if mode=='random' else self.source)
        if not meter.stop and graphs:
            seeds = ['m:'+w for w in concepts(goal.intent) if personal and 'm:'+w in profile.rows]
            try:
                trace,meter = activate(native,graphs,goal.intent,goal.domain,budget,evaluate,
                    propose if use_bridges else None,
                    'static' if mode in ('associative','random') else 'fixed' if mode=='fixed' else 'full',
                    seeds[:16],meter=meter)
            except TimeoutError:
                meter.stop = 'wall'
        for i,value in evidence.items():
            scores[i] += value
        reps = [z for k,z in projections if k=='representation']
        if reps and goal.output!='recall':
            scores += .05*(vs@unit(np.mean(reps,axis=0)))
        if goal.output=='recall':
            anchor.contradiction |= len(proofs)>1
            valid = [i for i in valid if i in proofs]
            if not proofs:
                anchor.gaps.append('missing verification')
        order = sorted(valid,key=lambda i:-scores[i])
        if len(order)>1:
            gap = float(scores[order[0]]-scores[order[1]])
            anchor.confidence = gap/(.1+gap)
        elif len(order)==1 and goal.output!='recall' and (required or excluded):
            gap = 1.
            anchor.confidence = 1.
        elif len(order)==1 and proofs and goal.output=='recall':
            gap = float(evidence[order[0]])
            anchor.confidence = gap/(.1+gap)
        else:
            gap = 0.
        answer = None
        if goal.output!='recall' and gap<.015 and not proofs:
            anchor.gaps.append('low separation')
        if (not anchor.contradiction and not anchor.gaps and gap>1e-7 and
                meter.stop not in ('wall','memory','cpu','activations') and
                (goal.output!='recall' or order[0] in proofs)):
            answer = order[0]
            anchor.unresolved.clear()
        elif not anchor.gaps:
            anchor.gaps.append('ambiguous or incomplete')
        if time.monotonic_ns()-meter.wall>budget.wall_ms*1000000 or time.process_time_ns()-meter.cpu+meter.native_ns>budget.cpu_ms*1000000:
            meter.stop = 'deadline'
            answer = None
        if not meter.stop:
            meter.stop = 'direct'
        stats = meter.report()
        stats['pathways'] = [{'src':s.path[-2],'dst':s.path[-1],'origin':s.origin,
                              'depth':len(s.path)-1,'signal':s.signal,'decision':s.decision}
                             for s in trace if len(s.path)>1]
        stats.update(bridges_used=[k for k,_ in projections],strategy=mode)
        return Answer(answer,tuple(map(float,scores)),anchor,trace,stats)
