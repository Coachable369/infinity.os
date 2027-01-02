"""Bounded, request-local deductions over signed types, comparative orders and named routes."""
from collections import defaultdict, deque
from functools import lru_cache
import re
from zipfile import ZipFile

from ard_reason import separate
from discourse_state import Finding, PRONOUNS
from semantic_roles import WORD, HEDGE
from semantic_scene import split
from sentence_inference import UNSAFE
from verified_reader import Verified

NAME=rf'(?:the )?({WORD}(?: of {WORD})?)'
AXES={'larger':'size','bigger':'size','smaller':'-size','heavier':'mass','lighter':'-mass',
      'faster':'speed','slower':'-speed','taller':'height','shorter':'-height',
      'older':'age','younger':'-age','earlier':'time','later':'-time',
      'before':'time','after':'-time','above':'vertical','below':'-vertical'}
DIRECTION={'north':'s','south':'n','east':'w','west':'e'}
ROLE=rf'({WORD} (?:of|to|on|with|from|in|for|by))'


# ------------------------=
# FUNC: paths
# DESC: Track shortest evidence paths without revisiting a node or expanding duplicate proofs.
# ------------------=
def paths(graph,start):
    seen={start:()}
    queue=deque([start])
    while queue:
        source=queue.popleft()
        for target,edge in graph.get(source,()):
            if target not in seen:
                seen[target]=seen[source]+(edge,)
                queue.append(target)
    return seen


# ------------------------=
# FUNC: ordered
# DESC: Normalize directional statements and questions onto separate strict partial orders.
# ------------------=
def ordered(text,query=False):
    if query:
        if m:=re.fullmatch(rf'does {NAME} fit (?:in|inside|into) {NAME}',text):
            return 'fit',m[2],m[1]
        if m:=re.fullmatch(rf'did {NAME} (?:happen|occur|take place) (before|after) {NAME}',text):
            text=f'{m[1]} is {m[2]} {m[3]}'
        elif text.startswith('is '):
            text=re.sub(rf'^is {NAME} ',r'\1 is ',text)
        else:
            return
    if m:=re.fullmatch(rf'{NAME} fits (?:in|inside|into) {NAME}',text):
        return 'fit',m[2],m[1]
    m=re.fullmatch(rf'{NAME} (?:is|was|happened|occurred|took place) (before|after|above|below|{WORD} than) {NAME}',text)
    if m and (axis:=AXES.get(m[2].removesuffix(' than'))):
        return (axis[1:],m[3],m[1]) if axis.startswith('-') else (axis,m[1],m[3])


# ------------------------=
# FUNC: compare
# DESC: Prove order by reachability, rejecting cycles and treating physical fit as directional.
# ------------------=
def compare(parts):
    query=ordered(parts[-1],True)
    if not query:
        return
    axis,a,b=query
    graphs=defaultdict(lambda:defaultdict(list))
    for i,line in enumerate(parts[:-1]):
        rel=ordered(line)
        if not rel:
            return
        kind,left,right=rel
        if left==right:
            return
        graphs[kind][left].append((right,i))
    for graph in graphs.values():
        if any(node in paths(graph,other) for node in graph for other,_ in graph[node]):
            return
    graph=graphs[axis]
    # A successful fit supports nested containment. Size alone cannot prove physical fit.
    if a!=b:
        for x,y,answer in ((a,b,'yes'),(b,a,'no')):
            if proof:=paths(graph,x).get(y):
                return Finding(answer,'strict_order',proof)


# ------------------------=
# FUNC: route
# DESC: Return the ordered directions only for an unambiguous simple route in the stated map.
# ------------------=
def route(parts):
    q=re.fullmatch(rf'(?:how (?:do|can) (?:i|you) (?:go|get|travel)|which way is it|what is the route) from {NAME} to {NAME}',parts[-1])
    if not q or q[1]==q[2]:
        return
    graph=defaultdict(list)
    for i,line in enumerate(parts[:-1]):
        m=re.fullmatch(rf'{NAME} (?:is|lies) (?:to the )?(north|south|east|west) of {NAME}',line)
        if not m or m[1]==m[3] or m[3] in paths(graph,m[1]):
            return
        graph[m[1]].append((m[3],(i,DIRECTION[m[2]])))
        graph[m[3]].append((m[1],(i,m[2][0])))
    if proof:=paths(graph,q[1]).get(q[2]):
        return Finding(','.join(d for _,d in proof),'route',tuple(i for i,_ in proof))


# ------------------------=
# FUNC: exceptions
# DESC: Load irregular noun forms from the same integrity-checked local taxonomy archive.
# ------------------=
@lru_cache(maxsize=1)
def exceptions():
    from reader_release import ROOT,digest
    path=ROOT.parent/'build/ariaes/wordnet.zip'
    if digest(path)!='cbda5ea6eef7f36a97a43d4a75f85e07fccbb4f23657d27b4ccbc93e2646ab59':
        raise ValueError('taxonomy integrity')
    with ZipFile(path) as z:
        return {p[0]:p[1] for line in z.read('wordnet/noun.exc').decode('ascii').splitlines()
                if len(p:=line.split())==2}


# ------------------------=
# FUNC: singular
# DESC: Normalize explicitly plural arguments without rewriting singular entity names.
# ------------------=
def singular(noun,declared):
    candidates={noun}
    if noun.endswith('s'):
        candidates.add(noun[:-1])
    if noun.endswith('es'):
        candidates.add(noun[:-2])
    if noun.endswith('ies'):
        candidates.add(noun[:-3]+'y')
    if noun in exceptions():
        candidates.add(exceptions()[noun])
    bound=candidates & declared
    if bound:
        return next(iter(bound)) if len(bound)==1 else None
    if noun in exceptions():
        return exceptions()[noun]
    if noun.endswith('ies'):
        return noun[:-3]+'y'
    if noun.endswith(('sses','shes','ches','xes','zes')):
        return noun[:-2]
    return noun[:-1] if noun.endswith('s') and not noun.endswith(('ss','us','is')) else noun


# ------------------------=
# FUNC: classify
# DESC: Build signed implications, preserve quantifier direction, and check satisfiability per individual.
# ------------------=
def classify(parts):
    q=parts[-1]
    kind=re.fullmatch(rf'(is|must) ({WORD}) (be )?(?:an? )?({WORD})',q)
    role=re.fullmatch(rf'(?:what|who) is ({WORD}) {ROLE}',q)
    if not role and (not kind or (kind[1]=='must')!=bool(kind[3])):
        return
    # The singular form in a question is evidence for spelling only, never membership.
    declared={kind[4]} if kind else set()
    for line in parts[:-1]:
        if m:=re.fullmatch(rf'(?:(every|each|no|only) )?({WORD}) is (?:not )?(?:an? )?({WORD})',line):
            declared.add(m[3])
            if m[1]:
                declared.add(m[2])
    rules=defaultdict(list)
    facts=defaultdict(list)
    attributes=defaultdict(list)
    for i,line in enumerate(parts[:-1]):
        if m:=re.fullmatch(rf'(every|each|no|all|only) ({WORD}) (is|are) (?:an? )?({WORD})',line):
            op,left,verb,right=m.groups()
            if verb=='are':
                left,right=singular(left,declared),singular(right,declared)
                if not left or not right:
                    return
            if op=='only':
                left,right=right,left
            positive=op!='no'
            rules[left,True].append(((right,positive),i))
            rules[right,not positive].append(((left,False),i))
        elif m:=re.fullmatch(rf'({WORD}) is (not )?(?:an? )?({WORD})',line):
            facts[m[1]].append(((m[3],not m[2]),i))
        elif m:=re.fullmatch(rf'({WORD}) are {ROLE} ({WORD})',line):
            owner,value=singular(m[1],declared),singular(m[3],declared)
            if not owner or not value:
                return
            attributes[owner,m[2]].append((value,i))
        else:
            return
    subject=role[1] if role else kind[2]
    if subject not in facts:
        return
    for entity,known in facts.items():
        links=dict(rules)
        links[None]=known
        closure=paths(links,None)
        del closure[None]
        if any((noun,not sign) in closure for noun,sign in closure):
            return
        if subject==entity:
            evidence=closure
    if role:
        answers={value:proof+(i,) for (noun,positive),proof in evidence.items() if positive
                 for value,i in attributes.get((noun,role[2]),())}
        if len(answers)==1:
            value,proof=next(iter(answers.items()))
            return Finding(value,'inherited_relation',proof)
    else:
        target=kind[4]
        for sign in (True,False):
            if proof:=evidence.get((target,sign)):
                return Finding('yes' if sign else 'no','type_inference',proof)
        # A necessity question can be refuted by an explicit consistent alternative.
        if kind[1]=='must' and any(target==n for n,_ in rules) and any(
                positive and (n,True) in rules for n,positive in evidence):
            alternative=paths(rules,(target,False))
            world=set(evidence)|set(alternative)
            if not any((n,not sign) in world for n,sign in world):
                return Finding('no','countermodel',tuple(sorted(world)))


# ------------------------=
# FUNC: deduce
# DESC: Account for all premises and refuse ambiguous identifiers, instructions and mixed evidence.
# ------------------=
def deduce(text):
    if not isinstance(text,str) or not 5<len(text)<=1536 or not text.endswith('?') or UNSAFE.search(text):
        return
    parts=split(text)
    if not parts:
        return
    lines=[s.lower() for s in parts]
    for line in lines:
        if (HEDGE.search(line.replace(' is not ',' is ')) or
                set(line.split()) & ((PRONOUNS-{'you'})|{'and','or','some','any','usually','often','sometimes','most'})):
            return
    if any('you' in line.split() for line in lines[:-1]):
        return
    return compare(lines) or route(lines) or classify(lines)


class Relational(Verified):
    # ------------------------=
    # FUNC: infer
    # DESC: Support standalone text queries without inspecting alternatives.
    # ------------------=
    def infer(self,stem,reason=None):
        # A choice request first traverses the complete verified path. In particular
        # its unordered inventory normalization must never sort directions.
        if reason is not None:
            return super().infer(stem,reason)
        return super().infer(stem) or deduce(stem)

    # ------------------------=
    # FUNC: batch
    # DESC: Recover unbound decisions while retaining signed margins, option order and prior vetoes.
    # ------------------=
    def batch(self,lines):
        values=super().batch(lines)
        self.before_relations=values.copy()
        cache={}
        for i,(text,t) in enumerate(zip(lines,self.traces,strict=True)):
            if values[i] or t['semantic']['reason'] not in ('case_collision','missing','unbound'):
                continue
            stem,options=separate(text)
            if stem not in cache:
                cache[stem]=deduce(stem)
            finding=cache[stem]
            if len(options)!=2 or not finding:
                continue
            labels=[s.rstrip('.').strip() for s in options]
            if labels.count(finding.value)!=1:
                continue
            values[i]=1.-2*labels.index(finding.value)
            t.update(final=values[i],changed=True,reading=vars(finding))
            self.counts[finding.operation]+=1
        return values
