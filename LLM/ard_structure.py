"""Compact typed graphs and compositional induction from observations, independent of answer choices."""
from dataclasses import dataclass
from itertools import product
import operator
from functools import lru_cache
from cag import Frame

OPERATORS = dict(add=operator.add,mul=operator.mul,sub=operator.sub,minimum=min,maximum=max)
ORDERED = {'before','above','inside','left','heavier','parent'}
COMPOSE = ORDERED|{'feeds'}


# ------------------------=
# FUNC: frames
# DESC: Project observed relations into CAG with explicit entity roles and condition scope.
# ------------------=
def frames(scene):
    result = []
    for e in scene.edges:
        result.append(Frame(e.source,properties=tuple(scene.properties.get(e.source,())),
            relations=((e.source,('not_' if e.negative else '')+e.kind,e.target),),
            requires=tuple(k for k,v in e.requires if v),excludes=tuple(k for k,v in e.requires if not v),
            confidence=e.score,provenance=e.provenance))
    return result


# ------------------------=
# FUNC: paths
# DESC: Find directed consequences while preserving missing premises, cycles and unsupported causal chains.
# ------------------=
def paths(scene,compose=True,extra_ordered=()):
    links,denied,missing = {},set(),set()
    for e in scene.edges:
        key = (e.source,e.kind,e.target)
        if any(scene.facts.get(k) is None for k,_ in e.requires):
            missing.add(key)
            continue
        if any(scene.facts[k]!=v for k,v in e.requires):
            continue
        if e.negative:
            denied.add(key)
        else:
            links[key] = (e,)
    frontier = list(links)
    for _ in range(7 if compose else 0):
        additions = {}
        for a,r,b in frontier:
            if r not in COMPOSE and r not in extra_ordered:
                continue
            for e in scene.edges:
                if r==e.kind and b==e.source and (e.source,r,e.target) in links and not e.negative:
                    key = a,r,e.target
                    if key not in links:
                        additions[key] = links[a,r,b]+links[b,r,e.target]
        if not additions:
            break
        if len(links)+len(additions)>512:
            raise ValueError('relation expansion limit')
        links.update(additions)
        frontier = list(additions)
    return links,denied,missing


# ------------------------=
# FUNC: signature
# DESC: Compare typed neighborhoods without memorizing names or accepting role reversals as proofs.
# ------------------=
def signature(scene):
    nodes = {n for e in scene.edges for n in (e.source,e.target)}
    return tuple(sorted(tuple(sorted((r.kind,r.source==n,r.negative,len(r.requires))
                         for r in scene.edges if n in (r.source,r.target))) for n in nodes))


@dataclass(frozen=True)
class Law:
    code: tuple
    size: int

    # ------------------------=
    # FUNC: predict
    # DESC: Execute a generated bounded arithmetic tree without evaluating source text.
    # ------------------=
    def predict(self,inputs):
        if len(inputs) not in (1,2) or any(type(x)!=int or abs(x)>1000000 for x in inputs):
            raise ValueError('input quota')
        stack = []
        for token in self.code:
            if type(token)==int:
                stack.append(inputs[token])
            elif token=='abs':
                stack[-1] = abs(stack[-1])
            else:
                b,a = stack.pop(),stack.pop()
                stack.append(OPERATORS[token](a,b))
            if abs(stack[-1])>10**18:
                raise OverflowError('numeric bound')
        return stack[0]


# ------------------------=
# FUNC: library
# DESC: Generate short compositions of primitive operations with a fixed CPU and memory ceiling.
# ------------------=
@lru_cache(maxsize=2)
def library(arity):
    if arity not in (1,2):
        raise ValueError('unsupported input count')
    layers = [[Law((i,),1) for i in range(arity)]]
    for depth in range(1,4):
        layer = []
        for j in range(depth):
            for a,b in product(layers[j],layers[depth-j-1]):
                for op in OPERATORS:
                    if op!='sub' and repr(a.code)>repr(b.code):
                        continue
                    layer.append(Law(a.code+b.code+(op,),depth+1))
        for a in layers[-1]:
            layer.append(Law(a.code+('abs',),depth+1))
        layers.append(layer)
    result = tuple(item for layer in layers for item in layer)
    if len(result)>8192:
        raise ValueError('expression search quota')
    return result


# ------------------------=
# FUNC: hypotheses
# DESC: Return competing explanations ranked by mismatch count and complexity on supplied observations only.
# ------------------=
def hypotheses(samples,candidates=None):
    if not 1<=len(samples)<=48 or len(samples[0]) not in (2,3) or len({len(s) for s in samples})!=1:
        raise ValueError('invalid observations')
    domain = library(len(samples[0])-1) if candidates is None else candidates
    result = []
    for law in domain:
        try:
            for j,row in enumerate(samples):
                if law.predict(row[:-1])!=row[-1]:
                    break
            else:
                result.append(law)
        except OverflowError:
            continue
    return sorted(result,key=lambda h:h.size)
