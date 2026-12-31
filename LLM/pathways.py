"""CPP. Fit compact transition preferences from checked traces, separate from the frozen specialist bank."""
from collections import Counter
from dataclasses import dataclass
import hashlib
import json
import math

from acf.graph import TOKEN, canonical
from dam import PAIR

VERSION = '0.1.0'
OPS = ('reverse','rotate','reflect','double','add','subtract','flip','union','intersect','invert',
       'filter','sort','prefix','difference','maximum','minimum')
FACULTIES = ('deduction','induction','math','spatial','physical','causal','analogy','transfer',
             'hypothesis','creative','diagnosis','verification')


# ------------------------=
# FUNC: step
# DESC: Execute a bounded primitive on an integer state. No evaluated code or prompt-derived instructions.
# ------------------=
def step(op,x):
    if op=='reverse':
        return x[::-1]
    if op=='rotate':
        return x[1:]+x[:1]
    if op=='reflect':
        return tuple(-v for v in x)
    if op=='double':
        return tuple(2*v for v in x)
    if op=='add':
        return tuple(v+1 for v in x)
    if op=='subtract':
        return tuple(v-1 for v in x)
    if op=='flip':
        return tuple(v^1 for v in x)
    if op=='union':
        return tuple(u|v for u,v in zip(x,x[1:]+x[:1]))
    if op=='intersect':
        return tuple(u&v for u,v in zip(x,x[1:]+x[:1]))
    if op=='invert':
        return tuple(int(not v) for v in x)
    if op=='filter':
        return tuple(max(0,v) for v in x)
    if op=='sort':
        return tuple(sorted(x))
    if op=='prefix':
        return tuple(sum(x[:i+1]) for i in range(len(x)))
    if op=='difference':
        return (x[0],)+tuple(b-a for a,b in zip(x,x[1:]))
    if op=='maximum':
        return tuple(max(u,v) for u,v in zip(x,x[1:]+x[:1]))
    if op=='minimum':
        return tuple(min(u,v) for u,v in zip(x,x[1:]+x[:1]))
    raise ValueError('unknown operation')


# ------------------------=
# FUNC: execute
# DESC: Apply at most four reversible or lossy operations, preserving intermediate state boundaries.
# ------------------=
def execute(path,x):
    if len(path)>4:
        raise ValueError('path limit')
    for op in path:
        x = step(op,x)
    return x


@dataclass(frozen=True)
class Problem:
    domain: str
    cues: tuple
    examples: tuple
    query: tuple
    depth: int = 3

    # ------------------------=
    # FUNC: __post_init__
    # DESC: Bound observations and validate shape, value and domain independently of the evaluator.
    # ------------------=
    def __post_init__(self):
        if (not TOKEN.fullmatch(self.domain) or not 1<=len(self.cues)<=8 or not all(TOKEN.fullmatch(w) for w in self.cues)
                or not 1<=len(self.examples)<=8 or not 1<=self.depth<=4 or not 1<=len(self.query)<=12):
            raise ValueError('problem quota')
        for row in (self.query,*(item for a,b in self.examples for item in (a,b))):
            if not isinstance(row,tuple) or len(row)!=len(self.query) or any(type(v)!=int or abs(v)>1000000 for v in row):
                raise ValueError('invalid state')


# ------------------------=
# FUNC: train
# DESC: Estimate shared and cue-specific transition utility from checked full trajectories and alternatives.
# ------------------=
def train(episodes):
    wins,losses = Counter(),Counter()
    counts = Counter()
    for number,(task,traces,truth) in enumerate(episodes,1):
        if number>50000 or not 2<=len(traces)<=32 or task.domain not in FACULTIES:
            raise ValueError('training quota')
        distinct = set()
        outcomes = set()
        for path in traces:
            if not 1<=len(path)<=task.depth or path in distinct:
                raise ValueError('invalid trajectory')
            distinct.add(path)
            success = all(execute(path,x)==y for x,y in (*task.examples,(task.query,truth)))
            outcomes.add(success)
            counts[task.domain,success] += 1
            tally = wins if success else losses
            prev = 'start'
            for op in path:
                for cue in ('global',*task.cues):
                    tally[cue,prev,op] += 1
                prev = op
            if len(wins)+len(losses)>32768:
                raise ValueError('pathway quota')
        if outcomes!={True,False}:
            raise ValueError('both outcomes required')
    if not counts:
        raise ValueError('empty corpus')
    return dict(version=VERSION,pair=list(PAIR),samples=number,
                counts=[[k,int(s),n] for (k,s),n in sorted(counts.items())],
                arcs=[[*k,wins[k],losses[k]] for k in sorted(wins.keys()|losses.keys())])


class Prior:
    # ------------------------=
    # FUNC: __init__
    # DESC: Accept only paired, digest-verified non-executable data and smooth credits against alternative counts.
    # ------------------=
    def __init__(self,data,digest):
        if len(data)>2097152 or hashlib.sha256(data).hexdigest()!=digest:
            raise ValueError('invalid policy digest')
        d = json.loads(data)
        if d['version']!=VERSION or d['pair']!=list(PAIR) or not 0<len(d['arcs'])<=32768:
            raise ValueError('unpaired prior')
        self.weights = {}
        for cue,prev,op,w,l in d['arcs']:
            if (not TOKEN.fullmatch(cue) or prev not in ('start',*OPS) or op not in OPS or
                    any(type(v)!=int or not 0<=v<=6400000 for v in (w,l)) or (cue,prev,op) in self.weights):
                raise ValueError('bad transition')
            self.weights[cue,prev,op] = (w-l)/(w+l+4)

    # ------------------------=
    # FUNC: weight
    # DESC: Blend general transitions and local task cues. Unseen combinations remain eligible.
    # ------------------=
    def weight(self,cues,prev,op):
        local = sum(self.weights.get((c,prev,op),0.) for c in cues)/len(cues)
        return .18*self.weights.get(('global',prev,op),0.)+.42*local


# ------------------------=
# FUNC: foundation
# DESC: Open the pinned portable pathway table separately from promotable artifacts.
# ------------------=
def foundation():
    from versions import ROOT
    with (ROOT/'bench/results/dam/cpp-0.1.0.json').open('rb') as stream:
        return Prior(stream.read(2097153),'dce10551b907838ccad995180dd022179b41a978ad2a145f99792b9e75e19391')
