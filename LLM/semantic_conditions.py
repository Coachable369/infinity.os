"""Signed event implications. Unknown and explicitly denied evidence are different states."""
import re
from semantic_scene import Result
from semantic_roles import WORD

# ------------------------=
# FUNC: atom
# DESC: Bind a named event or state and polarity without deriving a converse.
# ------------------=
def atom(phrase):
    m=re.fullmatch(rf'(?:the )?({WORD}) (?:is (not )?(true|false|on|off|active|inactive)|((?:does |will )?not |never )?(?:occurs?|happens?))',phrase)
    if m:
        name,neg,state,absent=m.groups()
        axis={'true':'truth','false':'truth','on':'switch','off':'switch','active':'activity','inactive':'activity'}.get(state,'event')
        return name,axis,(state not in ('false','off','inactive'))!=bool(neg or absent)

# ------------------------=
# FUNC: implication
# DESC: Forward-chain conjunctions, exceptions and nested sufficient conditions to a fixed point.
# ------------------=
def implication(parts):
    facts=set()
    policies=[]
    for raw in parts[:-1]:
        text=raw.lower()
        required=[]
        while text.startswith(('if ','when ')):
            segments=re.split(r', (?:then )?| then ',text,maxsplit=1)
            if len(segments)!=2:
                return
            term,text=segments
            required.extend(atom(t) for t in term.split(' ',1)[1].split(' and '))
        consequence,_,exception=text.partition(' unless ')
        if exception:
            e=atom(exception)
            if not e:
                return
            required.append((*e[:2],not e[-1]))
        target=atom(consequence)
        if not target or None in required or len(required)>6:
            return
        if required:
            policies.append((frozenset(required),target))
        else:
            facts.add(target)
    if not policies:
        return
    proof=[]
    for _ in policies:
        before=len(facts)
        for needs,result in policies:
            if needs<=facts and result not in facts:
                facts.add(result)
                proof.append((sorted(needs),result))
        if len(facts)==before:
            break
    if any((x,k,not v) in facts for x,k,v in facts):
        return Result(None,'implication',issue='contradiction')
    q=parts[-1].lower()
    m=re.fullmatch(rf'(will|does|is) (?:the )?({WORD}) (.+)',q)
    if m:
        target=atom(m[2]+' '+('is ' if m[1]=='is' else '')+m[3])
        if target:
            if target in facts or (*target[:2],not target[-1]) in facts:
                return Result(target in facts,'implication',tuple(proof))
            return Result(None,'implication',issue='missing')
