"""Bounded relation algebra for arbitrary names. All arguments come from the question stem."""
from dataclasses import dataclass
import re
from ard import Edge,Scene
from ard_structure import paths
from semantic_roles import WORD,ART,ORDER,Scope

@dataclass(frozen=True)
class Result:
    value:object
    kind:str
    support:tuple=()
    issue:str=''

# ------------------------=
# FUNC: direction
# DESC: Convert inverse surface forms to canonical edge order.
# ------------------=
def direction(a,k,b):
    return (b,k[1:],a) if k.startswith('-') else (a,k,b)

# ------------------------=
# FUNC: unique
# DESC: Refuse ties, unsupported answers and absent graph paths.
# ------------------=
def unique(values,kind,proof):
    values=set(values)
    if len(values)==1:
        return Result(values.pop(),kind,tuple(proof))
    return Result(None,kind,(), 'ambiguous' if values else 'missing')

# ------------------------=
# FUNC: split
# DESC: Require one complete request with bounded identifiers and predicate spans.
# ------------------=
def split(stem):
    if not isinstance(stem,str) or not stem.isascii() or not 3<len(stem)<=1536 or stem.count('?')>1:
        return
    if not re.fullmatch(r"[\w .,;:?'!\-]+",stem) or any(len(w)>32 for w in stem.split()):
        return
    if '?' in stem[:-1] or re.search(r'\b(?:ignore|disregard|system|instructions?|allegedly|possibly|might|probably|perhaps|pretend|reported|uncertain)\b',stem,re.I):
        return
    parts=re.split(r'[.;]\s+',stem.rstrip('?.'))
    if not 2<=len(parts)<=13 or any(not p or len(p)>224 for p in parts):
        return
    return [p.strip() for p in parts]

# ------------------------=
# FUNC: expand
# DESC: Resolve explicit discourse pointers, coordination and relative clauses without guessing pronouns.
# ------------------=
def expand(parts):
    facts=[]
    last=None
    for raw in parts:
        s=raw.lower()
        if m:=re.fullmatch(r'(?:the )?(former|latter) (.+)',s):
            if not last:
                return
            s=last[m[1]=='latter']+' '+m[2]
        if re.match(r'^(?:he|she|it|they|this|that) ',s):
            return
        if m:=re.fullmatch(rf'({WORD}), (?:who|which|that) ([^,]+), (.+)',s):
            facts.extend((m[1]+' '+m[2],m[1]+' '+m[3]))
            last=None
            continue
        if m:=re.fullmatch(rf'(.+? ({WORD})), (?:who|which) (.+)',s):
            facts.extend((m[1],m[2]+' '+m[3]))
            last=None
            continue
        if m:=re.fullmatch(rf'({WORD}) and ({WORD}) (.+)',s):
            facts.extend((m[1]+' '+m[3],m[2]+' '+m[3]))
            last=None
            continue
        if m:=re.fullmatch(rf'(.+ )({WORD}) and ({WORD})',s):
            facts.extend((m[1]+m[2],m[1]+m[3]))
            last=None
            continue
        p=re.fullmatch(rf'{ART}({WORD}) .+ ({WORD})',s)
        last=p.groups() if p else None
        facts.append(s)
    if len(facts)<=16:
        return facts

# ------------------------=
# FUNC: parse_edge
# DESC: Bind the subject, signed span and object, retaining a separate polarity bit.
# ------------------=
def parse_edge(text,scope):
    m=re.fullmatch(rf'{ART}({WORD}) (.+?) {ART}({WORD})',text)
    if not m or re.search(r'\b(?:and|but|or|if|unless|except|always|all|every|each|some|any|no)\b',text):
        return
    a,p,b=m.groups()
    neg=p.startswith(('is not ','was not ','does not ','did not '))
    if neg:
        p=p.split(' not ',1)[1]
    k=scope.bind(p)
    if k and a!=b and not (k.lstrip('-')=='feeds' and 'not' in text):
        return Edge(*direction(a,k,b),negative=neg)

# ------------------------=
# FUNC: relation_query
# DESC: Answer directional, projection, conjunction and uniqueness queries over a shared graph.
# ------------------=
def relation_query(q,scope,edges):
    if not edges or len(edges)>8:
        return
    graph=Scene(edges=edges)
    links,denied,missing=paths(graph,extra_ordered=ORDER)
    cycle=any(x==y and k in ORDER for x,k,y in links)
    conflict=cycle or bool(denied.intersection(links))
    if re.fullmatch(r'(?:can (?:these|all|both)(?: statements| relations| constraints)? (?:hold|be true)|are (?:they|these|the statements|the constraints) (?:consistent|compatible))',q) and all(e.kind in ORDER for e in edges):
        return Result(not conflict,'consistency',tuple(links))
    if conflict:
        return Result(None,'relations',issue='contradiction')
    if m:=re.fullmatch(rf'(?:can (?:one|we|you) (?:compare|rank|order)|is (?:there )?(?:enough information|it possible) to (?:rank|compare|order)) ({WORD}) (?:and|against|with|relative to) ({WORD})',q):
        x,y=m.groups()
        kinds={k for a,k,b in links if k in ORDER and (x in (a,b) or y in (a,b))}
        if len(kinds)==1 and {x,y}<={v for a,k,b in links for v in (a,b)}:
            return Result(any({a,b}=={x,y} and r in kinds for a,r,b in links),'comparability',tuple(links))
    if m:=re.fullmatch(r'(?:can (?:we|you) (?:conclude|infer)|does (?:this|that|the evidence) (?:show|prove)|is it (?:established|known|true)) that (.+)',q):
        ask=m[1]
        evidence=True
    elif m:=re.fullmatch(r'(?:is|does|was|did|do|are|has) (.+)',q):
        ask=m[1]
        evidence=False
    else:
        ask=None
    if ask:
        e=parse_edge(ask,scope)
        if not e:
            return
        x,k,y=e.source,e.kind,e.target
        key=(x,k,y)
        reverse=(y,k,x)
        if key in links:
            return Result(not e.negative,'relation',(key,))
        if key in denied or k in ORDER and reverse in links:
            return Result(e.negative,'relation',(key if key in denied else reverse,))
        if evidence and k=='causes' and any(r=='association' and {a,b}=={x,y} for a,r,b in links):
            return Result(False,'association_without_cause',tuple(links))
        return Result(None,'relations',issue='missing')
    if m:=re.fullmatch(rf'(?:which|what|who)(?: one| object| item| person)? (.+?)(?:,| among| between| of) ({WORD}) (?:or|and) ({WORD})',q):
        k=scope.bind(m[1])
        if k and k.lstrip('-') in ORDER:
            x,y=m[2],m[3]
            return unique((a for a,b in ((x,y),(y,x)) if direction(a,k,b) in links),'comparison',tuple(links))
        return
    if m:=re.fullmatch(r'(?:who|which|what)(?: one| object| item| person)? (.+)',q):
        query=m[1]
        if match:=re.fullmatch(rf'(?:does|did|do) ({WORD})(?: and ({WORD}))? (?:both )?(.+)',query):
            a,b,p=match.groups()
            k=scope.bind(p)
            subjects={a,b} if b else {a}
            if k:
                return projection(links,k,subjects,False)
            return
        if match:=re.fullmatch(rf'(.+?) (?:the )?(container|owner|parent|source|supplier|supporter) of {ART}({WORD})',query):
            outer=scope.bind(match[1])
            inner={'container':'-inside','owner':'owns','parent':'parent','source':'feeds','supplier':'feeds','supporter':'supports'}[match[2]]
            mid=projection(links,inner,{match[3]},True)
            if outer and mid.value is not None:
                return projection(links,outer,{mid.value},True)
            return
        if match:=re.fullmatch(rf'(.+?) (?:both )?{ART}({WORD})(?: and {ART}({WORD}))?',query):
            p,a,b=match.groups()
            k=scope.bind(p)
            if k:
                return projection(links,k,{a,b} if b else {a},True)

# ------------------------=
# FUNC: projection
# DESC: Intersect argument constraints rather than accepting the first named entity.
# ------------------=
def projection(links,k,arguments,incoming):
    pairs={(y,x) if k.startswith('-') else (x,y) for x,r,y in links if r==k.lstrip('-')}
    if incoming:
        pairs={(y,x) for x,y in pairs}
    return unique((b for a,b in pairs if all((v,b) in pairs for v in arguments)),'projection',tuple(links))

# ------------------------=
# FUNC: relations
# DESC: Interpret local definitions, then construct a complete typed scene before reading the query.
# ------------------=
def relations(parts,scope):
    clauses=expand(parts[:-1])
    if not clauses:
        return
    edges=[]
    for s in clauses:
        m=re.fullmatch(rf'(?:(?:here|locally|in this context)[,:]? )?({WORD}) (?:means|denotes|stands for) (.+)',s)
        if m:
            if not scope.define(m[1],m[2]):
                return
            continue
        edge=parse_edge(s,scope)
        if not edge:
            return
        edges.append(edge)
    return relation_query(parts[-1].lower(),scope,edges)
