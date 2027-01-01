"""Interpreters for small dynamic worlds, dimensioned rates and monotonic rules."""
from collections import defaultdict
import re
from semantic_roles import ART,WORD
from semantic_scene import Result,unique

N=r'([0-9]{1,7})'

# ------------------------=
# FUNC: singular
# DESC: Normalize plural count nouns without conflating arbitrary entity spellings.
# ------------------=
def singular(token):
    if token.endswith('ies'):
        return token[:-3]+'y'
    return token[:-1] if token.endswith('s') and not token.endswith('ss') else token

# ------------------------=
# FUNC: quantities
# DESC: Derive quantity dimensions and signed changes from observations across clauses.
# ------------------=
def quantities(parts,scope):
    clauses=[s for p in parts[:-1] for s in re.split(r',? (?:and then|and|then) ',p.lower())]
    if len(clauses)>12:
        return
    amounts={}
    rates={}
    owner=unit=None
    for clause in clauses:
        m=re.fullmatch(rf'(?:each|every|per) ({WORD}) (.+?) {N} ({WORD})',clause)
        if m:
            source,p,n,target=m.groups()
            if scope.bind(p,'count') not in ('stock','get'):
                return
            source,target=singular(source),singular(target)
            if source in rates or source==target or source in amounts and len(amounts)>1:
                return
            rates[source]=(target,int(n))
            continue
        m=re.fullmatch(rf'(.+?) {N}(?: ({WORD}))?(?: more)?',clause)
        if not m:
            return
        phrase,n,token=m.groups()
        k=scope.bind(phrase,'count') if owner else None
        if k is None:
            m=re.fullmatch(rf'{ART}({WORD}) (.+)',phrase)
            if not m:
                return
            who,p=m.groups()
            k=scope.bind(p,'count')
            if who in ('he','she','they','it'):
                if not owner:
                    return
            elif owner and who!=owner:
                return
            else:
                owner=who
        if token and token!='more':
            unit=singular(token)
        if not unit or not owner or not k:
            return
        if k=='stock':
            if unit in amounts:
                return
            amounts[unit]=int(n)
        elif k in ('get','lose') and unit in amounts:
            amounts[unit]+=int(n)*(1 if k=='get' else -1)
            if amounts[unit]<0:
                return Result(None,'inventory',issue='negative_balance')
        else:
            return
    ask=parts[-1].lower()
    m=re.fullmatch(rf'(?:how many|(?:what is )?the (?:number|count) of) ({WORD})(?: (?:in total|altogether|are there|remain|are left|are remaining|are needed|does ({WORD}) (?:own|have|hold)(?: now)?))?',ask)
    if not m or (m[2] and m[2] not in (owner,'she','he','it','they')):
        return
    requested=singular(m[1])
    for source,n in list(amounts.items()):
        while source in rates:
            target,factor=rates[source]
            if target in amounts or n*factor>10**15:
                return
            n*=factor
            amounts[target]=n
            source=target
    if requested in amounts and all(k in amounts for k in rates):
        return Result(amounts[requested],'inventory',tuple(amounts.items()))

# ------------------------=
# FUNC: rules
# DESC: Compute finite positive closure and explicit denials without assuming the converse.
# ------------------=
def rules(parts):
    facts=set()
    denied=set()
    rules=[]
    for raw in parts[:-1]:
        s=raw.lower()
        if m:=re.fullmatch(rf'(?:all|every|each|any) ({WORD}) (?:is|are) (not )?{ART}({WORD})',s):
            normalize=singular if ' are ' in s else str
            rules.append((normalize(m[1]),normalize(m[3]),bool(m[2])))
        elif m:=re.fullmatch(rf'(?:when|if) ({WORD}) (?:happens|occurs|is true),? (?:then )?({WORD}) (?:occurs|happens|is true)',s):
            rules.append((m[1],m[2],False))
        elif m:=re.fullmatch(rf'({WORD}) (?:occurs|happens|is true)',s):
            facts.add(('@',m[1]))
        elif m:=re.fullmatch(rf'{ART}({WORD}) is (not )?{ART}({WORD})',s):
            (denied if m[2] else facts).add((m[1],m[3]))
        else:
            return
    if not facts or not rules:
        return
    for _ in range(len(rules)):
        prior=len(facts)
        for x,k in tuple(facts):
            for cause,effect,negative in rules:
                if k==cause:
                    (denied if negative else facts).add((x,effect))
        if prior==len(facts):
            break
    if denied & facts:
        return Result(None,'rules',issue='contradiction')
    ask=parts[-1].lower()
    if m:=re.fullmatch(rf'is {ART}({WORD}) (not )?{ART}({WORD})',ask):
        key=m[1],m[3]
        if key in (facts|denied):
            return Result((key in facts)!=bool(m[2]),'rules',tuple(rules))
    if m:=re.fullmatch(rf'(?:does|will) ({WORD}) (?:happen|occur)',ask):
        if ('@',m[1]) in facts:
            return Result(True,'rules',tuple(rules))
    if m:=re.fullmatch(rf'what (?:follows from|results from|is implied by) ({WORD})',ask):
        return unique((b for a,b,n in rules if a==m[1] and not n and ('@',a) in facts),'rules',rules)

# ------------------------=
# FUNC: events
# DESC: Follow movement, possession, transfers and drops while retaining their time order.
# ------------------=
def events(parts):
    places={}
    carriers={}
    last=()
    visits=defaultdict(list)
    transfers=[]
    for raw in parts[:-1]:
        s=raw.lower()
        if m:=re.fullmatch(rf'({WORD}(?: and {WORD})?) (?:journeyed|went|moved|travelled|traveled|walked|ran|returned|headed)(?: back)? (?:to|into) {ART}({WORD})',s):
            who,where=m.groups()
            if who in ('he','she','they'):
                if len(last)!=(2 if who=='they' else 1) or len(places)>len(last):
                    return
                actors=last
            else:
                actors=tuple(who.split(' and '))
            last=actors
            for actor in actors:
                places[actor]=where
                visits[actor].append(where)
        elif m:=re.fullmatch(rf'({WORD}) (picked up|took|grabbed|got|acquired|discarded|dropped|put down|left) {ART}({WORD})(?: there)?',s):
            who,op,obj=m.groups()
            if who in ('he','she','they'):
                return
            last=(who,)
            if op in ('discarded','dropped','put down','left'):
                if carriers.get(obj)!=who or who not in places:
                    return
                del carriers[obj]
                places[obj]=places[who]
            else:
                if obj in carriers:
                    return
                carriers[obj]=who
                places.pop(obj,None)
        elif m:=re.fullmatch(rf'({WORD}) (?:gave|handed|passed|sent|delivered) {ART}({WORD}) to ({WORD})',s):
            who,obj,target=m.groups()
            if carriers.get(obj,who)!=who:
                return
            transfers.append((who,obj,target))
            carriers[obj]=target
            last=()
        else:
            return
    q=parts[-1].lower()
    if m:=re.fullmatch(rf'where (?:is|can i find) {ART}({WORD})(?: (?:now|currently))?',q):
        subject=carriers.get(m[1],m[1])
        if subject in places:
            return Result(places[subject],'location',(m[1],subject))
    if m:=re.fullmatch(rf'is {ART}({WORD}) (?:in|at) {ART}({WORD})',q):
        subject=carriers.get(m[1],m[1])
        if subject in places:
            return Result(places[subject]==m[2],'location',(m[1],subject))
    if m:=re.fullmatch(rf'where was ({WORD}) before {ART}({WORD})',q):
        hist=visits[m[1]]
        if hist.count(m[2])==1 and hist.index(m[2])>0:
            return Result(hist[hist.index(m[2])-1],'history',tuple(hist))
    if m:=re.fullmatch(rf'how many (?:objects|items|things) (?:is|does) ({WORD}) (?:carrying|have|hold|holding)',q):
        if m[1] in places or m[1] in carriers.values():
            return Result(sum(a==m[1] for a in carriers.values()),'inventory',tuple(carriers.items()))
    if m:=re.fullmatch(rf'who (?:holds|has|is carrying|received) {ART}({WORD})',q):
        if m[1] in carriers:
            return Result(carriers[m[1]],'owner',(m[1],))
    if m:=re.fullmatch(rf'who (?:gave|handed|sent|passed) {ART}({WORD})(?: to ({WORD}))?',q):
        return unique((a for a,x,b in transfers if x==m[1] and (not m[2] or b==m[2])),'transfer',transfers)
    if m:=re.fullmatch(rf'what did ({WORD}) (?:give|hand|send|pass) (?:to )?({WORD})',q):
        return unique((x for a,x,b in transfers if (a,b)==m.groups()),'transfer',transfers)
