"""Small, closed semantic algebra for the experimental host reader. No execution of user code."""
from dataclasses import dataclass
from itertools import permutations
import re
from ard import Edge,Scene
from ard_structure import paths
from pathways import step

ID=r'[a-z0-9_]{1,31}'
NUM=r'-?\d{1,6}'
ARTICLE=r'(?:(?:a|an|the) )?'
COUNT={'once':1,'twice':2,'double':2,'thrice':3,'one':1,'two':2,'three':3,'four':4,'five':5,'six':6,'seven':7,'eight':8,'nine':9,'ten':10}
TIMES=r'(?:once|twice|thrice|(?:\d{1,2}|one|two|three|four|five|six|seven|eight|nine|ten) times)'

@dataclass(frozen=True)
class Plan:
    op:str
    facts:tuple
    goal:tuple
    kind:str=''

@dataclass(frozen=True)
class Finding:
    value:object
    evidence:tuple
    alternatives:tuple=()
    gap:str=''

# ------------------------=
# FUNC: count
# DESC: Decode bounded repetition without executing expressions.
# ------------------=
def count(word):
    token=word.split()[0]
    return int(token) if token.isdigit() else COUNT[token]

# ------------------------=
# FUNC: relations
# DESC: Normalize directional predicates, coordinated lists and terminal constraints.
# ------------------=
def relations(parts,ask):
    edges=[]
    anchors=[]
    for part in parts:
        for clause in re.split(r'\s+and\s+(?=\w+ (?:is |must |occurs |comes |before |after |precedes |follows ))',part):
            m=re.fullmatch(rf'({ID}) (?:is|comes) (?:the )?(first|last)',clause)
            if m:
                anchors.append(m.groups())
                continue
            m=re.fullmatch(rf'(?:(?:put|process|place|run|schedule) )?({ID}) (?:(?:must|is|occurs|comes|happens|runs|goes) )?(before|after|precede[s]?|follow[s]?|earlier than|later than|above|below|left of|right of|faster than|slower than|heavier than|lighter than) ({ID}(?: and {ID})*)',clause)
            if not m:
                return
            x,k,targets=m.groups()
            pairs={'above':('above',False),'below':('above',True),'left of':('left',False),'right of':('left',True),
                'faster than':('faster',False),'slower than':('faster',True),'heavier than':('heavier',False),'lighter than':('heavier',True)}
            kind,reverse=pairs.get(k,('before',k in ('after','follow','follows','later than')))
            for y in targets.split(' and '):
                edges.append((y,kind,x) if reverse else (x,kind,y))
    if not edges or len({k for x,k,y in edges})!=1:
        return
    kind=edges[0][1]
    nodes={x for a,_,b in edges for x in (a,b)}|{a for a,_ in anchors}
    if len(nodes)>8 or len(edges)>24:
        return
    for x,k in anchors:
        if kind!='before':
            return
        edges.extend((x,kind,y) if k=='first' else (y,kind,x) for y in sorted(nodes-{x}))
    if re.fullmatch(r'(?:which|what|give|list|find)(?: is| the| a| valid| correct| possible| full| complete)* (?:schedule|order|sequence)(?: works| is valid| is correct)?',ask) and kind=='before':
        goal=('order',)
    elif (m:=re.fullmatch(r'(?:who|which|what)(?: \w+){0,3} (first|last|earliest|latest|fastest|slowest|highest|lowest|heaviest|lightest)',ask)):
        adj=m[1]
        if adj not in {'before':'first last earliest latest','above':'highest lowest','faster':'fastest slowest','heavier':'heaviest lightest'}.get(kind,'').split():
            return
        goal=('max' if adj in ('last','latest','slowest','lowest','lightest') else 'min',)
    elif m:=re.fullmatch(rf'is ({ID}) (before|after|above|below|faster than|slower than|heavier than|lighter than|left of|right of) ({ID})',ask):
        relation,rev=pairs.get(m[2],('before',m[2]=='after'))
        if relation!=kind:
            return
        goal=('test',m[3],m[1]) if rev else ('test',m[1],m[3])
    else:
        return
    return Plan('order',tuple(dict.fromkeys(edges)),goal,kind)

# ------------------------=
# FUNC: classify
# DESC: Bind universal implications separately from observations on one subject.
# ------------------=
def classify(parts,ask):
    implications=[]
    observations=[]
    for part in parts:
        if m:=re.fullmatch(rf'(?:all|every|each) {ARTICLE}({ID}) (?:is|are) {ARTICLE}({ID})',part):
            a,b=m.groups()
            if part.startswith('all ') and all(len(w)>3 and w.endswith('s') and not w.endswith(('ss','us','is')) for w in (a,b)):
                a,b=a[:-1],b[:-1]
            implications.append((a,b))
        elif m:=re.fullmatch(rf'only {ARTICLE}({ID}) can be {ARTICLE}({ID})',part):
            implications.append((m[2],m[1]))
        elif m:=re.fullmatch(rf'({ID}) implies ({ID})',part):
            a,b=m.groups()
            if part.startswith('all ') and all(len(w)>3 and w.endswith('s') and not w.endswith(('ss','us','is')) for w in (a,b)):
                a,b=a[:-1],b[:-1]
            implications.append((a,b))
        elif m:=re.fullmatch(rf'((?:item |object |entity )?{ID}) is (not )?{ARTICLE}({ID})',part):
            observations.append((m[1],m[3],not m[2]))
        else:
            return
    if not implications or not observations or len({x[0] for x in observations})!=1:
        return
    subject=observations[0][0]
    if ask in ('what follows','what can be concluded','what can we conclude','what must be true'):
        goal=('deduce',subject)
    elif m:=re.fullmatch(rf'is (it|{re.escape(subject)}) (not )?{ARTICLE}({ID})',ask):
        goal=('test',subject,m[3],bool(m[2]))
    else:
        return
    return Plan('implication',(tuple(implications),tuple(observations)),goal)

# ------------------------=
# FUNC: networks
# DESC: Discover two disconnected directed graphs and a requested correspondence.
# ------------------=
def networks(parts,ask):
    m=re.fullmatch(rf'(?:which|what) (?:vertex|node|object|part|point) (?:corresponds to|matches|maps to|plays the role of) ({ID})',ask)
    if not m:
        return
    edges=[]
    for p in parts:
        p=re.sub(r'^in (?:a |the )?(?:other|second|matching|another|parallel|first) (?:network|graph|system) ?,? ','',p)
        for s in re.split(r',? and (?=(?:only )?\w+ (?:feeds|connects to|links to|points to|supplies|sends to) )',p):
            s=re.sub(r'^(?:node|tank|vertex|device|only) ','',s.strip(' ,'))
            if not s:
                continue
            b=re.fullmatch(rf'({ID}) (?:feeds|connects to|links to|points to|supplies|sends to) ({ID}(?: and {ID})*)',s)
            if not b:
                return
            edges.extend((b[1],x) for x in b[2].split(' and '))
    nodes=set(x for e in edges for x in e)
    if m[1] not in nodes or len(nodes)>12:
        return
    return Plan('mapping',tuple(sorted(set(edges))),(m[1],))

# ------------------------=
# FUNC: plane
# DESC: Compile frame-specific reflections and directed quarter turns in mention order.
# ------------------=
def plane(parts,ask):
    if not re.fullmatch(r'(?:where (?:is (?:it|the point|the marker)(?: now)?|does it (?:end|land|finish))|(?:what (?:is|are)|give|find) (?:its |the )?(?:new |final )?(?:coordinates|position|location|result))',ask):
        return
    ops=[]
    start=None
    for clause in parts:
        for part in re.split(r',? (?:and then|then|and) ',clause):
            if m:=re.fullmatch(rf'(?:{ARTICLE}(?:point|marker|object|dot|vector)(?: {ID})? )?(?:starts?|begins?|is|lies) at \(({NUM}),\s*({NUM})\)',part):
                if start is not None or ops:
                    return
                start=tuple(map(int,m.groups()))
            elif m:=re.fullmatch(r'(?:reflect|mirror)(?: it)? (?:over|across|in|about) (?:the )?(horizontal|vertical|x|y)[ -]axis',part):
                ops.append(('mirror',m[1] in ('horizontal','x')))
            elif m:=re.fullmatch(r'(?:rotate|turn)(?: it)? ?(counterclockwise|anticlockwise|clockwise|left|right)? ?(?:by )?(90|180|270|360) degrees? ?(counterclockwise|anticlockwise|clockwise|left|right)?(?: (?:around|about) (?:the )?origin)?',part):
                a,n,b=m.groups()
                if a and b or not (a or b) and n not in ('180','360'):
                    return
                ops.append(('turn',(int(n)//90*(-1 if (a or b) in ('right','clockwise') else 1))%4))
            else:
                return
    if start and 0<len(ops)<=12:
        return Plan('plane',tuple(ops),start)

# ------------------------=
# FUNC: affine
# DESC: Parse a restricted affine expression as coefficients and an iteration count.
# ------------------=
def affine(parts,ask):
    if not re.fullmatch(r'(?:what (?:remains|is (?:the )?(?:result|output|value|answer|final value))|find the (?:result|output))',ask):
        return
    if len(parts)!=2:
        return
    m=re.fullmatch(r'(?:[a-z0-9_]+ ){1,4}maps ([a-z]) to (.+)',parts[0])
    use=re.fullmatch(rf'(?:apply (?:it|the function)|(?:it|the function) is (?:used|applied)) ({TIMES}) (?:on|to|with) ({NUM})',parts[1])
    if not m or not use or not 1<=count(use[1])<=20:
        return
    if re.search(r'\d\s+\d',m[2]):
        return
    terms=re.sub(r'\s+(plus|minus)\s+',lambda m:'+' if m[1]=='plus' else '-',m[2])
    terms=re.sub(r'\b(?:twice|double) ', '2*',terms).replace(' times ','*').replace(' ','')
    if not re.fullmatch(r'[+-]?(?:\d{1,6}\*?[a-z]?|[a-z])(?:[+-](?:\d{1,6}\*?[a-z]?|[a-z])){0,9}',terms):
        return
    a=b=0
    for t in re.findall('[+-]?[^+-]+',terms):
        if t.endswith(m[1]):
            coef=t[:-1].rstrip('*')
            a+=int(coef+'1' if coef in ('','+','-') else coef)
        elif t.lstrip('+-').isdigit():
            b+=int(t)
        else:
            return
    return Plan('affine',(a,b,count(use[1])),(int(use[2]),))

# ------------------------=
# FUNC: transitions
# DESC: Bind a state, a binary observation stream and an explicit pair predicate.
# ------------------=
def transitions(parts,ask):
    if len(parts)!=2 or not re.fullmatch(r'(?:final state|what is (?:the |its )?(?:final )?state|is it (?:on|off))',ask):
        return
    init=re.fullmatch(r'(?:\w+ ){1,4}(?:starts|begins|is) (?:initially )?(on|off)',parts[0])
    event=re.fullmatch(r'(?:toggle|flip|switch)(?: once)? (?:for|at|on) (?:each|every) (?:adjacent |consecutive )?(change|transition|equal pair|unequal pair|matching pair) in ([01]{2,64})',parts[1])
    if init and event:
        return Plan('transition',(init[1]=='on',event[1] in ('equal pair','matching pair'),event[2]),(ask,))

# ------------------------=
# FUNC: compile_plan
# DESC: Require full consumption of the facts and question before evaluating any proposal.
# ------------------=
def compile_plan(stem):
    parts=re.split(r'[.;]\s+',re.sub(r'\s+',' ',stem.strip()).rstrip('?.'))
    if not 2<=len(parts)<=18 or len(stem)>2048 or any(len(x)>320 for x in parts):
        return
    names=re.findall('[A-Za-z0-9_]+',stem)
    for word in set(names):
        if word!=word.lower() and word.lower() in names and word.lower() not in (
            'a','an','the','it','in','is','what','which','all','every','only','and','then'):
            return
    *facts,ask=[part.lower() for part in parts]
    for parser in (plane,transitions,affine,networks,classify,relations):
        plan=parser(facts,ask)
        if plan:
            return plan


# ------------------------=
# FUNC: solve_order
# DESC: Prove uniqueness by examining all currently eligible roots at every step.
# ------------------=
def solve_order(plan):
    edges=plan.facts
    left={v for a,_,b in edges for v in (a,b)}
    links=paths(Scene(edges=[Edge(*e) for e in edges]),extra_ordered=(plan.kind,))[0]
    if any(a==b for a,_,b in links):
        return Finding(None,edges,gap='cycle')
    goal=plan.goal[0]
    if goal=='test':
        _,x,y=plan.goal
        for a,b,result in ((x,y,True),(y,x,False)):
            if (a,plan.kind,b) in links:
                return Finding(result,tuple((e.source,e.kind,e.target) for e in links[a,plan.kind,b]))
        return Finding(None,edges,gap='disconnected')
    result=[]
    while left:
        blocked={a if goal=='max' else b for a,k,b in edges if a in left and b in left}
        roots=left-blocked
        if len(roots)!=1:
            return Finding(None,edges,tuple(sorted(roots)),gap='ambiguous')
        x=roots.pop()
        if goal!='order':
            return Finding(x,edges)
        left.remove(x)
        result.append(x)
    return Finding(tuple(result),edges)

# ------------------------=
# FUNC: deduce
# DESC: Compare positive entailment and contrapositive closure without assuming a converse.
# ------------------=
def deduce(plan):
    rules,obs=plan.facts
    known={(k,b) for _,k,b in obs}
    start=known.copy()
    for _ in range(len(rules)):
        old=known.copy()
        for a,b in rules:
            if (a,True) in old:
                known.add((b,True))
            if (b,False) in old:
                known.add((a,False))
        if old==known:
            break
    if any((k,not v) in known for k,v in known):
        return Finding(None,rules,gap='contradiction')
    if plan.goal[0]=='test':
        _,_,k,negative=plan.goal
        value=next((v!=negative for name,v in known if k==name),None)
        return Finding(value,rules,gap='missing' if value is None else '')
    derived=tuple(sorted(known-start))
    return Finding(derived or None,rules,gap='' if derived else 'missing')

# ------------------------=
# FUNC: correspond
# DESC: Retain every consistent bijection and require agreement on the requested node.
# ------------------=
def correspond(plan):
    edges=set(plan.facts)
    remaining={x for e in edges for x in e}
    groups=[]
    while remaining:
        part={min(remaining)}
        for _ in range(len(remaining)):
            part.update(x for e in edges if part.intersection(e) for x in e)
        remaining-=part
        groups.append(tuple(sorted(part)))
    if len(groups)!=2 or len(groups[0])!=len(groups[1]):
        return Finding(None,plan.facts,gap='incompatible')
    src,dst=sorted(groups,key=lambda g:plan.goal[0] not in g)
    first={(a,b) for a,b in edges if a in src}
    second=edges-first
    possible=set()
    for p in permutations(dst):
        m=dict(zip(src,p))
        if {(m[a],m[b]) for a,b in first}==second:
            possible.add(m[plan.goal[0]])
    return Finding(next(iter(possible)) if len(possible)==1 else None,plan.facts,tuple(sorted(possible)),
                   '' if len(possible)==1 else 'ambiguous' if possible else 'incompatible')

# ------------------------=
# FUNC: compute
# DESC: Evaluate iterated transforms with a bounded independent numerical consistency check.
# ------------------=
def compute(plan):
    if plan.op=='order':
        return solve_order(plan)
    if plan.op=='implication':
        return deduce(plan)
    if plan.op=='mapping':
        return correspond(plan)
    if plan.op=='plane':
        x,y=plan.goal
        z=complex(x,y)
        history=[]
        for op,n in plan.facts:
            if op=='turn':
                z*=1j**n
                for _ in range(n):
                    x,y=step('reverse',(x,-y))
            else:
                z=z.conjugate()*(1 if n else -1)
                x,y=(x,-y) if n else (-x,y)
            history.append((x,y))
        if complex(x,y)!=z:
            return Finding(None,tuple(history),gap='inconsistent')
        return Finding((x,y),tuple(history))
    if plan.op=='affine':
        a,b,n=plan.facts
        x=plan.goal[0]
        values=[]
        for _ in range(n):
            x=a*x+b
            if abs(x)>10**12:
                return Finding(None,tuple(values),gap='overflow')
            values.append(x)
        if x!=a**n*plan.goal[0]+b*sum(a**j for j in range(n)):
            return Finding(None,tuple(values),gap='inconsistent')
        return Finding(x,tuple(values))
    if plan.op!='transition':
        raise ValueError('unknown primitive')
    state,equal,bits=plan.facts
    changes=[]
    for j,(a,b) in enumerate(zip(bits,bits[1:]),1):
        if (a==b)==equal:
            state=bool(step('flip',(int(state),))[0])
            changes.append(j)
    if plan.goal[0].startswith('is it'):
        return Finding(state==plan.goal[0].endswith(' on'),tuple(changes))
    return Finding('on' if state else 'off',tuple(changes))

# ------------------------=
# FUNC: render
# DESC: Convert a proved value into content without access to a choice label.
# ------------------=
def render(plan,finding):
    v=finding.value
    if v is None:
        return ()
    if isinstance(v,bool):
        return ('yes' if v else 'no',)
    if plan.op=='implication':
        return tuple('it is '+('' if truth else 'not ')+name for name,truth in v)
    if plan.op=='order' and isinstance(v,tuple):
        return (' '.join(v),)
    return (str(v),)

# ------------------------=
# FUNC: bind
# DESC: Match exactly one alternative only after solving the detached stem.
# ------------------=
def bind(plan,finding,options):
    answers=render(plan,finding)
    if not answers or len(options)!=2:
        return 0
    matches=[]
    for j,option in enumerate(options):
        value=option.strip().lower().rstrip('.')
        if plan.op=='implication':
            value=re.sub(r'^it is (not )?(?:an? |the )',lambda m:'it is '+(m[1] or ''),value)
        if plan.op=='plane':
            value=re.sub(r',\s*',', ',value)
        if plan.op=='order' and isinstance(finding.value,tuple):
            value=' '.join(re.split(r'[\s,>]+',value))
            if ' ' not in value and all(len(v)==1 for v in finding.value):
                value=' '.join(value)
        if value in answers:
            matches.append(1-2*j)
    return matches[0] if len(matches)==1 else 0
