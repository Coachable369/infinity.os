"""Bounded evidence comparison. All predictions precede inspection of possible answers."""
from dataclasses import dataclass,asdict,field,replace
from itertools import product
import re
import numpy as np
from ard import Scene,extract,literal
from ard_structure import hypotheses,paths,ORDERED,frames,signature
from acf.engine import Goal
from acf.graph import Budget


@dataclass
class Verdict:
    value: object = None
    state: str = 'unknown'
    evidence: tuple = ()
    alternatives: tuple = ()
    request: str = ''
    stats: dict = field(default_factory=dict)
    law: object = None


# ------------------------=
# FUNC: distinguish
# DESC: Propose a low-cost observation on which the leading explanations disagree.
# ------------------=
def distinguish(candidates,arity):
    for p in product((1,2,4,7,0),repeat=arity):
        if len({c.predict(p) for c in candidates})>1:
            return p
    return ()


# ------------------------=
# FUNC: induction
# DESC: Reject conflicting inputs and explicitly report non-identifiability among simplest consistent laws.
# ------------------=
def induction(scene):
    if not scene.samples or not scene.probe:
        return Verdict(request='Supply matched measurements and the inputs to change.')
    fits = hypotheses(scene.samples)
    if not fits:
        state = 'conflict' if len({r[:-1] for r in scene.samples})<len(set(scene.samples)) else 'unsupported'
        return Verdict(state=state,request='Check the observations or supply a missing variable.')
    leaders = [c for c in fits if c.size==fits[0].size]
    probe = distinguish(leaders,len(scene.probe))
    predictions = {law.predict(scene.probe) for law in leaders}
    stats = dict(fits=len(fits),leaders=len(leaders),complexity=fits[0].size,probe=probe)
    examples = tuple((law.code,law.predict(scene.probe)) for law in leaders[:8])
    request = ('Measure the outcome at '+str(probe)+'.') if probe else ''
    if len(predictions)>1:
        return Verdict(state='ambiguous',alternatives=examples,request=request,stats=stats)
    return Verdict(predictions.pop(),'hypothesis',alternatives=examples,request=request,stats=stats,law=fits[0])


# ------------------------=
# FUNC: infer
# DESC: Verify consequences against the complete graph and never infer a mechanism solely from co-occurrence.
# ------------------=
def infer(scene,verify=True,extra_ordered=()):
    if scene.gaps:
        return Verdict(request=scene.gaps[0])
    if scene.samples:
        if verify:
            return induction(scene)
        # Unverified regression comparator, no arithmetic enumeration or consistency filter.
        if scene.probe and len(scene.probe)==2 and len(scene.samples)>=3:
            x = np.asarray([r[:-1] for r in scene.samples],dtype=float)
            w = np.linalg.lstsq(np.column_stack([x,np.ones(len(x))]),np.array([r[-1] for r in scene.samples]),rcond=None)[0]
            return Verdict(round(float(np.dot((*scene.probe,1),w))),'estimate')
        return Verdict(request='More measurements are needed.')
    if not scene.query:
        return Verdict(request='Which relationship should be checked?')
    q = scene.query
    key,reverse = (q.source,q.kind,q.target),(q.target,q.kind,q.source)
    try:
        links,denied,missing = paths(scene,compose=verify,extra_ordered=extra_ordered)
    except ValueError:
        return Verdict(request='Separate the connected components.')
    stats = dict(links=len(links),depth=max((len(v) for v in links.values()),default=0))
    if verify and (key in links and key in denied or key in links and reverse in links and (q.kind in ORDERED or q.kind in extra_ordered)):
        return Verdict(state='conflict',request='Resolve the opposing statements.',stats=stats)
    if q.direct and key in links and not (len(links[key])==1 and links[key][0].direct):
        return Verdict(state='missing',request='Is the relationship immediate or indirect?',stats=stats)
    if key in links:
        return Verdict(not q.negative,'supported',links[key],stats=stats)
    if key in denied or (reverse in links and (q.kind in ORDERED or q.kind in extra_ordered)):
        return Verdict(q.negative,'refuted',links.get(reverse,()),stats=stats)
    if key in missing:
        return Verdict(state='missing',request='Is the required condition satisfied?',stats=stats)
    if q.kind=='causes':
        return Verdict(state='insufficient',request='What happens when the proposed cause alone changes?',stats=stats)
    return Verdict(request='Provide a connection between the two objects.',stats=stats)


# ------------------------=
# FUNC: simulate
# DESC: Re-evaluate a copy with altered conditions or numeric inputs, leaving original observations intact.
# ------------------=
def simulate(scene,observed=None,inputs=None):
    if observed and any(type(v)!=bool or k not in {a for e in scene.edges for a,_ in e.requires}
                        for k,v in observed.items()):
        raise ValueError('unknown intervention')
    if inputs is not None and (not scene.samples or len(inputs)!=len(scene.samples[0])-1):
        raise ValueError('incompatible probe')
    return infer(replace(scene,facts={**scene.facts,**(observed or {})},
                         probe=tuple(inputs) if inputs is not None else scene.probe))


# ------------------------=
# FUNC: review
# DESC: Submit typed alternatives to the original bounded ACF and record independent support or disagreement.
# ------------------=
def review(engine,scene,v):
    if not scene.query or not v.evidence or v.state!='supported':
        return v
    q = scene.query
    goal = Goal(f'{q.source} {q.kind} {q.target}',(q.target,q.source),
                'effect' if q.kind=='causes' else 'analogy','relations',
                examples=tuple((e.source,e.target) for e in v.evidence))
    answer = engine.activate(goal,budget=Budget(steps=4,experts=4,activations=32))
    v.stats.update(specialists=answer.stats['specialists'],cycles=answer.stats['cycles'],
                   bridges=answer.stats['bridges_used'],review=answer.index)
    if answer.index==1:
        v.stats['disagreement'] = True
    return v


# ------------------------=
# FUNC: separate
# DESC: Extract a task description without exposing response alternatives to the discovery interface.
# ------------------=
def separate(text):
    if not isinstance(text,str) or len(text)>8192:
        return '',()
    parts = re.split(r'\s+[AB]\)\s+',text.removesuffix(' Answer A or B.'))
    return (parts[0],tuple(s.strip().lower() for s in parts[1:])) if len(parts)==3 else (text,())


# ------------------------=
# FUNC: choose
# DESC: Match a committed prediction to an option. Insufficient evidence answers only explicit evidence questions.
# ------------------=
def choose(stem,options,v):
    if len(options)!=2 or options[0]==options[1]:
        return 0
    if v.value is None:
        if v.state not in ('insufficient','conflict','missing') or not re.search(r'\b(evidence|established|supported|justified)\b',stem.lower().rsplit('.',1)[-1]):
            return 0
        prediction = 'no'
    elif type(v.value)==bool:
        prediction = 'yes' if v.value else 'no'
    else:
        prediction = str(v.value)
    return int(options[0]==prediction)-int(options[1]==prediction)
