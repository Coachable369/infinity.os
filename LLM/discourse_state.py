"""Bounded, request-local event and spatial inference. No observations are persisted."""
from collections import defaultdict
from dataclasses import dataclass
import re

from semantic_scene import split
from semantic_roles import WORD,ART

TIME=('yesterday','this morning','this afternoon','this evening','tonight','tomorrow')
PRONOUNS={'he','she','they','it','we','you','him','her','them','someone','somebody','nobody'}
NUMBER='zero one two three four five six seven eight nine ten eleven twelve'.split()
MOVE=r'(?:went|walked|headed|travelled|traveled|moved|journeyed|returned|ran|drove|flew|cycled|sailed|relocated)(?: back)? (?:to|into)|arrived (?:in|at)|entered'
PICK=r'got|grabbed|picked up|took|collected|acquired|retrieved|carried'
DROP=r'put down|dropped|left|discarded|released|deposited'
PLACE=r'(?:is|was) (?:in|at|inside)'
NEGATIVE=r'(?:is|was) (?:no longer|not) (?:in|at)'
LIMIT=12


@dataclass(frozen=True)
class Finding:
    value:str
    operation:str
    support:tuple


# ------------------------=
# FUNC: chronology
# DESC: Resolve explicit time phrases before applying transitions, abstaining on mixed clocks.
# ------------------=
def chronology(clauses):
    rows=[]
    for i,clause in enumerate(clauses):
        s=re.sub(r'^(?:then|next|afterwards?|subsequently|later|finally|first),? ','',clause.lower())
        matches=[(j,t) for j,t in enumerate(TIME) if s.startswith(t+' ') or s.startswith(t+', ') or s.endswith(' '+t)]
        if len(matches)>1:
            return
        stamp=-1
        if matches:
            stamp,t=matches[0]
            s=s[len(t):].lstrip(', ') if s.startswith(t) else s[:-len(t)-1]
        rows.append((stamp,i,s))
    if any(t>=0 for t,_,_ in rows) and (any(t<0 for t,_,_ in rows) or len(set(t for t,_,_ in rows))!=len(rows)):
        return
    return sorted(rows)


# ------------------------=
# FUNC: inventory
# DESC: Derive the complete named inventory under an explicit story-world interpretation.
# ------------------=
def inventory(query,owners,actors):
    m=re.fullmatch(r'(how many (?:objects|items|things)|what(?: (?:objects|items|things))?) (?:is|does) (\w+) (?:carrying|holding|have|hold|carry)(?: now)?',query)
    if not m or m[2] not in actors:
        return
    items=sorted(k for k,v in owners.items() if v==m[2])
    return NUMBER[len(items)] if m[1].startswith('how') else ','.join(items) or 'nothing'


# ------------------------=
# FUNC: timeline
# DESC: Track participant groups, possession, location history and disjunctions without choosing a referent by gender.
# ------------------=
def timeline(parts):
    rows=chronology(parts[:-1])
    if not rows:
        return
    places={}
    owners={}
    history=defaultdict(list)
    excluded=defaultdict(set)
    actors=set()
    previous=()
    for stamp,i,s in rows:
        if move:=re.fullmatch(rf'({WORD}(?: and {WORD})?) (?:(?:{MOVE}|{PLACE}|{NEGATIVE}) {ART}({WORD})|(?:is|was) either in {ART}({WORD}) or (?:in )?{ART}({WORD}))',s):
            group=tuple(move[1].split(' and '))
            if move[1] in ('he','she','they'):
                if stamp>=0 or len(previous)!=(2 if move[1]=='they' else 1):
                    return
                group=previous
            if len(set(group))!=len(group) or any(a in PRONOUNS or a in owners for a in group):
                return
            previous=group
            actors.update(group)
            for actor in group:
                if re.search(r'\b(no longer|not)\b',s):
                    if places.get(actor)=={move[2]}:
                        if 'no longer' not in s:
                            return
                        places.pop(actor)
                    excluded[actor].add(move[2])
                    continue
                dest={move[2]} if move[2] else {move[3],move[4]}
                if dest & (PRONOUNS|actors):
                    return
                if re.search(r'\b(?:is|was) (?:in|at|inside)\b',s) and actor in places and places[actor].isdisjoint(dest):
                    return
                places[actor]=dest
                excluded[actor].clear()
                for name in [actor]+[o for o,a in owners.items() if a==actor]:
                    if not history[name] or history[name][-1]!=dest:
                        history[name].append(dest)
        elif event:=re.fullmatch(rf'({WORD}) ({PICK}|{DROP}|gave|handed|passed|delivered) {ART}({WORD})(?: to ({WORD}))?(?: there)?',s):
            a,op,obj,b=event.groups()
            if a in PRONOUNS or obj in PRONOUNS or b in PRONOUNS or a==obj or obj in actors or a in owners:
                return
            actors.add(a)
            previous=(a,)
            if b:
                if op not in ('gave','handed','passed','delivered') or b in (a,obj) or owners.get(obj,a)!=a:
                    return
                previous=()
                actors.add(b)
                owners[obj]=b
            elif re.fullmatch(PICK,op):
                if obj in owners:
                    return
                owners[obj]=a
            elif re.fullmatch(DROP,op) and owners.get(obj)==a:
                del owners[obj]
                places[obj]=places.get(a,set())
            else:
                return
            loc=places.get(owners.get(obj,obj),set())
            if loc and (not history[obj] or history[obj][-1]!=loc):
                history[obj].append(loc)
        else:
            return
    q=parts[-1].lower()
    support=tuple(i for _,i,_ in rows)
    if value:=inventory(q,owners,actors):
        return Finding(value,'inventory',support)
    if m:=re.fullmatch(rf'where (?:was|had) {ART}({WORD})(?: been)? (?:just |immediately )?before {ART}({WORD})',q):
        visits=history[m[1]]
        ids=[j for j,v in enumerate(visits) if m[2] in v]
        if len(ids)==1 and ids[0]>0 and len(visits[ids[0]])==len(visits[ids[0]-1])==1:
            return Finding(next(iter(visits[ids[0]-1])),'prior_location',support)
    if m:=re.fullmatch(rf'where (?:is|can i find) {ART}({WORD})(?: now| currently)?',q):
        loc=places.get(owners.get(m[1],m[1]),set())
        if len(loc)==1:
            return Finding(next(iter(loc)),'location',support)
    if m:=re.fullmatch(rf'is {ART}({WORD}) (?:in|at|inside) {ART}({WORD})',q):
        actor=owners.get(m[1],m[1])
        dest=m[2]
        loc=places.get(actor,set())
        if dest in excluded[actor] or loc and dest not in loc:
            return Finding('no','exclusion',support)
        if loc=={dest}:
            return Finding('yes','location',support)
        if dest in loc:
            return Finding('maybe','uncertain_location',support)


# ------------------------=
# FUNC: locate
# DESC: Solve consistent relative positions in independent connected components.
# ------------------=
def locate(parts):
    offsets={'north':(0,1),'south':(0,-1),'east':(1,0),'west':(-1,0),
             'left':(-1,0),'right':(1,0),'above':(0,1),'below':(0,-1)}
    graph=defaultdict(list)
    noun=rf'{ART}({WORD}(?: {WORD})?)'
    for clause in parts[:-1]:
        m=re.fullmatch(rf'{noun} is (?:to the )?({"|".join(offsets)})(?: of)? {noun}',clause.lower())
        if not m or m[1]==m[3]:
            return
        x,y=offsets[m[2]]
        graph[m[3]].append((m[1],x,y))
        graph[m[1]].append((m[3],-x,-y))
    q=parts[-1].lower()
    m=re.fullmatch(rf'is {noun} (?:to the )?({"|".join(offsets)})(?: of)? {noun}',q)
    if not m or m[1] not in graph or m[3] not in graph:
        return
    pos={m[3]:(0,0)}
    stack=[m[3]]
    while stack:
        node=stack.pop()
        x,y=pos[node]
        for name,dx,dy in graph[node]:
            dest=(x+dx,y+dy)
            if name in pos:
                if pos[name]!=dest:
                    return
            else:
                pos[name]=dest
                stack.append(name)
    if m[1] in pos:
        x,y=pos[m[1]]
        dx,dy=offsets[m[2]]
        if x*dx+y*dy:
            return Finding('yes' if x*dx+y*dy>0 else 'no','relative_position',tuple(range(len(parts)-1)))


# ------------------------=
# FUNC: discourse
# DESC: Reject malformed, over-budget and identity-colliding contexts before state transitions.
# ------------------=
def discourse(stem):
    parts=split(stem)
    if not parts or len(parts)>LIMIT+1:
        return
    names={}
    for i,clause in enumerate(parts):
        for word in re.findall(r'[a-zA-Z][a-zA-Z0-9_]*',clause):
            key=word.lower()
            if key in PRONOUNS or key in ('is','where','the','how','what','a','this','then','afterwards','yesterday','today'):
                continue
            if names.setdefault(key,word)!=word:
                return
    return timeline(parts) or locate(parts)
