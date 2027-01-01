"""Scoped relationship observations. Only the existing DAM verifier may authorize changes."""
import re
from ard import KINDS,words
from dam_route import Index
from dam_learning import observation
from pathways import Problem,execute

LABELS = tuple(KINDS)+tuple('-'+k for k in KINDS if k not in ('unknown','property','association'))


# ------------------------=
# FUNC: context
# DESC: Retain negation, word order and function words that distinguish directions. Never store raw sentences.
# ------------------=
def context(span):
    if len(span)>480 or not re.fullmatch('[a-zA-Z ]+',span):
        raise ValueError('unsupported evidence')
    tokens = tuple(w for w in span.lower().split() if w not in ('a','an','the','is','was','are'))
    if not 1<=len(tokens)<=12 or any(len(t)>32 for t in tokens):
        raise ValueError('relation context budget')
    return tokens


# ------------------------=
# FUNC: propose
# DESC: Bind a single relationship interpretation to context and verifier-owned evidence, never the answer.
# ------------------=
def propose(span,label,ok,reference,domain='relations'):
    if label not in LABELS:
        raise ValueError('unsupported relationship')
    return observation('r:interpret','c:relation'+str(LABELS.index(label)),domain,'semantic',
                       context(span),ok,reference)


class Experience:
    # ------------------------=
    # FUNC: __init__
    # DESC: Snapshot an authorized profile and retain scoped verified successes and counterexamples only.
    # ------------------=
    def __init__(self,store,rank,domain='relations'):
        self.index = Index(store)
        revision,_,records = store.snapshot()
        if revision!=self.index.rev:
            raise ValueError('changed profile')
        self.domain,self.rank = domain,rank
        self.events = {}
        self.used = 0
        for m in records:
            if (m.junction=='r:interpret' and m.kind=='semantic' and m.domain==domain
                    and m.origin=='verified' and not m.source and re.fullmatch(r'c:relation\d{1,2}',m.decision)):
                i = int(m.decision[10:])
                if i<len(LABELS):
                    self.events.setdefault(m.terms,[]).append((LABELS[i],m))

    # ------------------------=
    # FUNC: __call__
    # DESC: Refuse disputed claims and use approved sense bindings without activating untrusted text.
    # ------------------=
    def __call__(self,span):
        self.index.check()
        ranked = self.rank(span)
        try:
            terms = context(span)
        except ValueError:
            return ranked
        evidence = self.events.get(terms,())
        if not evidence:
            return ranked
        self.used += 1
        denied = {label for label,m in evidence if m.losses>=m.wins}
        positive = [(label,m) for label,m in evidence if m.wins>m.losses]
        if len(positive)>1 or any(m.contested for _,m in positive):
            return []
        if positive:
            label,m = positive[0]
            return [(label,min(.99,.64+.35*m.strength))]
        return [(k,p) for k,p in ranked if k not in denied]


# ------------------------=
# FUNC: procedural
# DESC: Verify scalar candidate transformations using the existing CPP search and every supplied example.
# ------------------=
def procedural(engine,scene):
    if not scene.samples or len(scene.probe)!=1 or not 2<=len(scene.samples)<=8 or scene.gaps:
        return None
    examples = tuple(((x,),(y,)) for x,y in scene.samples)
    task = Problem('math',('scale','change'),examples,scene.probe)
    result = engine.reason(task)
    if result.value is not None and all(execute(result.path,x)==y for x,y in examples):
        return result
    return None
