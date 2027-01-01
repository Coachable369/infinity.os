"""Experimental CPU discovery. No benchmark identifiers, answer keys or evaluation imports."""
from dataclasses import dataclass,field
import hashlib
import re
from collections import Counter
import numpy as np
from cag import Frame,IDENT

WORD = r'[a-zA-Z][a-zA-Z0-9_]{0,31}'
NAME = r'[A-Z][a-zA-Z0-9_]{0,31}'
WIDTH = 2048
KINDS = ('above','before','inside','left','feeds','causes','parent','heavier','association','property','unknown')
# Literal baseline and vocabulary of the symbolic relation algebra.
LITERAL = {k:k for k in KINDS[:-1]}
LITERAL.update({'after':'-before','below':'-above','right':'-left','contains':'-inside',
                'lighter':'-heavier','child':'-parent','cause':'causes','correlates':'association'})


@dataclass(frozen=True)
class Edge:
    source: str
    kind: str
    target: str
    score: float = field(compare=False,default=1.)
    provenance: str = field(compare=False,default='literal')
    requires: tuple = ()
    negative: bool = False
    direct: bool = False


@dataclass
class Scene:
    edges: list = field(default_factory=list)
    facts: dict = field(default_factory=dict)
    properties: dict = field(default_factory=dict)
    samples: list = field(default_factory=list)
    variables: tuple = ()
    query: object = None
    probe: tuple = ()
    gaps: list = field(default_factory=list)
    alternatives: list = field(default_factory=list)
    spans: list = field(default_factory=list)


# ------------------------=
# FUNC: words
# DESC: Extract content words from a relation span without consuming entity labels as features.
# ------------------=
def words(span):
    return [w for w in re.findall('[a-z]+',span.lower()) if w not in
            {'a','an','the','was','is','of','to','by','has','than','been','were','in','be','are','on','it'}]


# ------------------------=
# FUNC: encode
# DESC: Embed phrases with bounded sparse word, morphology and adjacency features learned entirely locally.
# ------------------=
def encode(span):
    if len(span)>512:
        raise ValueError('relation span exceeds limit')
    tokens = words(span)
    vec = np.zeros(WIDTH,dtype=np.float32)
    for word in tokens:
        stems = [word]
        for suffix in ('ing','ed','es','s','er','ly'):
            if word.endswith(suffix) and len(word)>len(suffix)+2:
                stems.append(word[:-len(suffix)])
        for feature,weight in ([(s,2.) for s in stems]+[(word[i:i+3],.43) for i in range(len(word)-2)]):
            code = int.from_bytes(hashlib.blake2s(feature.encode(),digest_size=4).digest(),'little')
            vec[code%WIDTH] += weight if code&WIDTH else -weight
    for marker in ('by','from','than','with','into'):
        if marker in span.lower().split():
            vec[('by','from','than','with','into').index(marker)] += .5
    return vec/max(1.,float(np.linalg.norm(vec)))


# ------------------------=
# FUNC: literal
# DESC: Use only direct predicate names and their inverses for the untrained comparison.
# ------------------=
def literal(span):
    labels = {LITERAL[w] for w in words(span) if w in LITERAL}
    return [(labels.pop(),1.)] if len(labels)==1 else []


# ------------------------=
# FUNC: relation
# DESC: Bind two mentions by the predicted direction, preserving contradictory and conditional claims.
# ------------------=
def relation(a,span,b,rank,scene,conditions=(),negative=False,query=False):
    ranked = rank(span)
    scene.spans.append((a,span,b))
    if not ranked or ranked[0][0]=='unknown' or ranked[0][1]<.19:
        scene.gaps.append('Unresolved relation: '+span)
        return None
    if len(ranked)>1:
        scene.alternatives.append(ranked[:3])
        if ranked[0][1]-ranked[1][1]<.035:
            scene.gaps.append('Ambiguous relation: '+span)
            return None
    label,score = ranked[0]
    if label.startswith('-'):
        a,b = b,a
    kind = label.lstrip('-')
    # A parent is an ancestor, but a multi-hop ancestry path cannot establish immediate parenthood.
    direct = kind=='parent' and bool(re.search(r'\b(parent|child|father|mother|daughter|son)\b',span.lower()))
    return Edge(a,kind,b,float(score),'literal' if rank is literal else 'learned',conditions,negative,direct)


# ------------------------=
# FUNC: quantities
# DESC: Identify measured variables and output from aligned quantity mentions, refusing incompatible schemas.
# ------------------=
def quantities(s,scene,question):
    hits = re.findall(r'(?<![.\w+-])(-?\d{1,6})\s+([a-zA-Z]+)\b',s)
    if not hits:
        return False
    if len(hits)!=len(re.findall(r'[-+]?\d+(?:\.\d+)?',s)) or len(hits) not in ((1,2) if question else (2,3)):
        scene.gaps.append('Unsupported quantity expression')
        return True
    keys = tuple(k.lower() for v,k in hits)
    values = tuple(int(v) for v,k in hits)
    if len(set(keys))!=len(keys):
        scene.gaps.append('Specify distinct measured quantities')
    elif question:
        cols = scene.variables
        if scene.probe:
            scene.gaps.append('Multiple measurement objectives')
        elif len(cols)==len(keys)+1 and set(keys)<set(cols):
            # Select the dependent measurement by exclusion, preserving training row order.
            order = sorted(range(len(cols)),key=lambda j:cols[j] not in keys)
            scene.variables = tuple(cols[j] for j in order)
            scene.samples = [tuple(row[j] for j in order) for row in scene.samples]
            scene.probe = tuple(values[keys.index(k)] for k in scene.variables[:-1])
        else:
            scene.gaps.append('Missing or incompatible input units')
    elif not scene.variables or set(scene.variables)==set(keys):
        scene.variables = scene.variables or keys
        scene.samples.append(tuple(values[keys.index(k)] for k in scene.variables))
    else:
        scene.gaps.append('Measurements require a common schema')
    return True


# ------------------------=
# FUNC: noun_pair
# DESC: Resolve two determiner phrases using explicit subject boundaries and prior mention identities.
# ------------------=
def noun_pair(s,known):
    parts = re.split(r'\b(?:the|an|a)\s+',s,flags=re.I)
    if len(parts)!=3 or parts[0] or not re.fullmatch(r'[a-zA-Z]+(?: [a-zA-Z]+){0,3}',parts[2]):
        return None
    tokens = parts[1].lower().split()
    split = next((i for i,w in enumerate(tokens) if w in ('is','was','are','were','has','does','did')),None)
    if split is None:
        split = next((i for i in range(min(4,len(tokens)-1),0,-1) if '_'.join(tokens[:i]) in known),1)
    a,b = '_'.join(tokens[:split]),parts[2].lower().replace(' ','_')
    if not 1<=split<=4 or split>=len(tokens) or not IDENT.fullmatch(a) or not IDENT.fullmatch(b):
        return None
    return a,' '.join(tokens[split:]),b


# ------------------------=
# FUNC: clauses
# DESC: Expand explicit subject coordination and local relative clauses without guessing pronoun referents.
# ------------------=
def clauses(text):
    for part in re.findall(r'[^.!?;]+[.!?;]?',text):
        relative = re.fullmatch(r'(.+\b('+NAME+r')),\s+(?:who|which)\s+(.+)',part)
        if relative and not part.endswith('?'):
            yield relative[1]
            yield relative[2]+' '+relative[3]
        elif not part.endswith('?') and not re.search(r'\d',part):
            yield from re.split(r'\s+and\s+(?='+NAME+r'\s+)',part)
        else:
            yield part


# ------------------------=
# FUNC: extract
# DESC: Stream one clause at a time into bounded typed working memory. Record every unsupported clause.
# ------------------=
def extract(text,rank=literal):
    scene = Scene()
    if not isinstance(text,str) or not text.strip() or len(text)>8192:
        scene.gaps.append('Supply a description of at most 8192 characters')
        return scene
    parts = list(clauses(text))
    if len(parts)>48 or any(len(p)>480 for p in parts):
        scene.gaps.append('Split the description into shorter clauses')
        return scene
    known = set()
    for part in parts:
        s = part.strip().rstrip('.?!;').strip()
        question = part.rstrip().endswith('?')
        if quantities(s,scene,question):
            continue
        s = re.sub(r'^(?:In|At|On|During) [^,]{1,64},\s*','',s)
        state = re.fullmatch(f'({NAME}) is (present|absent|enabled|disabled)',s)
        if state:
            key = state[1].lower()
            value = state[2] in ('present','enabled')
            if key in scene.facts and scene.facts[key]!=value:
                scene.gaps.append('Conflicting condition '+key)
            scene.facts[key] = value
            continue
        prop = re.fullmatch(f'({NAME}) (?:is|looks|appears) (?:a |an )?([a-z]+)',s)
        if prop:
            values = scene.properties.setdefault(prop[1].lower(),[])
            if len(values)>=32:
                scene.gaps.append('Property limit exceeded')
                continue
            values.append(prop[2])
            continue
        conditions = ()
        clause = re.search(r'\s+(?:only )?(?:if|when|provided that) ('+NAME+r') is (present|absent|enabled|disabled)$',s)
        if clause:
            conditions = ((clause[1].lower(),clause[2] in ('present','enabled')),)
            s = s[:clause.start()]
        # Avoid treating the first word of a sentence as a proper noun if it is syntax.
        s = re.sub(r'^(?:Is|Does|Did|Was|Can|Will|Are|Would|If|Switching|Turning|Increasing|Removing|Adding)\s+','',s)
        pair = noun_pair(s,known)
        mentions = list(re.finditer(r'\b'+NAME+r'\b',s))
        if pair:
            a,span,b = pair
        elif len(mentions)==2 and mentions[0][0].lower() not in ('a','an','the'):
            first,last = mentions
            a,span,b = first[0].lower(),s[first.end():last.start()].strip(),last[0].lower()
            if a in ('she','he','it','they') or b in ('she','he','it','they'):
                scene.gaps.append('Which object does the pronoun refer to?')
                continue
        else:
            scene.gaps.append('Identify both entities in: '+s)
            continue
        known.update((a,b))
        negative = bool(re.search(r'\b(?:not|no|never|cannot)\b',span.lower()))
        e = relation(a,span,b,rank,scene,conditions,negative,question)
        if not e:
            continue
        if question:
            if scene.query:
                scene.gaps.append('Multiple objectives')
            scene.query = e
        else:
            scene.edges.append(e)
    return scene
