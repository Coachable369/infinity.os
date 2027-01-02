"""Bounded, request-local role binding for changes of custody and paired assignments."""
from dataclasses import dataclass
import re

from discourse_state import Finding, MOVE, PICK, DROP
from semantic_roles import WORD, ART, HEDGE
from semantic_state import singular
from sentence_inference import UNSAFE
from ordered_scene import ordered_scene
from understanding import Integrated, UNBOUND

ACTOR=rf'({WORD})'
VALUE=rf'({WORD}(?: {WORD}){{0,3}})'
INVALID=UNBOUND | set('to by from with in on and or at than allegedly probably suddenly neither nor unknown another is was were then during before after later now otherwise'.split())
PREFIX=re.compile(r'^(?:first|second|third|fourth|fifth|then|next|finally|last|lastly|afterwards|later|after that|subsequently|initially|at (?:first|the (?:start|beginning)(?: of (?:the |a )?\w+)?)),? ')
END=re.compile(r'^(?:finally|now|currently|at the end(?: of (?:the |a )?\w+)?|after (?:all )?(?:the )?(?:trades|swaps|exchanges|transfers)),? ')
EXCHANGE=r'(?:swaps?|swapped|exchanges?|exchanged|trades?|traded|switch(?:es|ed)?)'
REFERENT=rf'({WORD}(?: {WORD}){{0,3}}?)'
ASSIGN=r'(?:has|had|holds|held|owns|carries|is holding|is carrying|starts with|begins with|is assigned|was assigned|is paired with|is partnered with|is dancing with|is matched with)'
COMMON={'items','things','objects','assignments','belongings','possessions'}


# ------------------------=
# FUNC: transfer_roles
# DESC: Recover predicate aliases only when two independent training projections agree on roles.
# ------------------=
def transfer_roles(rules):
    views={}
    for rule in rules:
        if len(rule.clauses)!=2 or rule.diversity<3 or rule.observations<4:
            continue
        query,fact=map(tuple,rule.clauses)
        if len(fact)!=6 or fact[2]!='the' or fact[4]!='to' or not isinstance(fact[1],str):
            continue
        roles=(fact[0],fact[3],fact[5])
        if (query,roles)==(('what','did',1,'give','to',2),(1,0,2)):
            views.setdefault(fact[1],set()).add('object')
        if (query,roles)==(('who','did',1,'give','the',2,'to'),(1,2,0)):
            views.setdefault(fact[1],set()).add('recipient')
    return frozenset(k for k,v in views.items() if len(v)==2 and re.fullmatch(WORD,k))


@dataclass(frozen=True)
class Change:
    kind:str
    sender:str
    recipient:str
    item:str


# ------------------------=
# FUNC: transfer
# DESC: Convert active, passive, dative and recipient-first views into a directed event.
# ------------------=
def transfer(line,verbs):
    if not verbs:
        return
    verb='(?:'+'|'.join(sorted(verbs))+')'
    if m:=re.fullmatch(rf'{ACTOR} {verb} {ART}{VALUE} to {ACTOR}',line):
        return Change('give',m[1],m[3],m[2])
    if m:=re.fullmatch(rf'{ACTOR} {verb} {ACTOR} (?:the |a |an ){VALUE}',line):
        return Change('give',m[1],m[2],m[3])
    passive='|'.join('given' if v=='gave' else v for v in sorted(verbs))
    if m:=re.fullmatch(rf'{ART}{VALUE} was (?:{passive}) to {ACTOR} by {ACTOR}',line):
        return Change('give',m[3],m[2],m[1])
    if m:=re.fullmatch(rf'{ACTOR} (?:was (?:{passive}) {ART}{VALUE} by|received {ART}{VALUE} from) {ACTOR}',line):
        return Change('give',m[4],m[1],m[2] or m[3])


# ------------------------=
# FUNC: matches
# DESC: Require a compatible noun head, a declared semantic role or a generic assignment.
# ------------------=
def matches(label,item,role):
    return (not label or label in COMMON or label in (role,role+'s',item)
            or singular(label)==item.split()[-1])


# ------------------------=
# FUNC: parse_group
# DESC: Identify a declared participant set without dropping an unknown action or premise.
# ------------------=
def parse_group(line):
    m=re.fullmatch(rf'({WORD}(?:(?:, (?:and )?| and ){WORD}){{1,11}}) (?:are|each have|each hold) (.+)',line)
    if not m:
        return
    names=re.split(r', (?:and )?| and ',m[1])
    if len(names)!=len(set(names)) or set(names)&INVALID:
        return
    if not re.fullmatch(r'(?:playing (?:a |the )?\w+|\w+ at a \w+(?: \w+)?|on the same team|(?:each )?(?:holding |carrying )?(?:a |an )?\w+)',m[2]):
        return
    typed=re.fullmatch(r'(?:each )?(?:holding |carrying )?(?:a |an )?(\w+)',m[2])
    return set(names),typed[1] if typed else None


# ------------------------=
# FUNC: event_answer
# DESC: Replay every event with a unique identity map and query only a supported snapshot.
# ------------------=
def event_answer(stem,verbs,issues=None,observation=False):
    if (not isinstance(stem,str) or not 4<=len(stem)<=1536 or not stem.isascii() or
            not stem.isprintable() or UNSAFE.search(stem) or '?' in stem[:-1]):
        return
    if not re.search(rf'\b(?:{EXCHANGE}|given|received)\b',stem,re.I) and not verbs.intersection(stem.lower().replace('.',' ').split()):
        return
    raw=re.split(r'[.;] +',' '.join(stem.split()).rstrip('?.'))
    if not 2<=len(raw)<=26 or any(not r or len(r)>512 for r in raw):
        return
    names={}
    for word in re.findall(r'\b[A-Za-z][A-Za-z0-9_]*\b',stem):
        k=word.lower()
        if k not in ('a','an','the','at','who','what','which','is','then','and','after','before','they','first','now','last','finally','initially') and names.setdefault(k,word)!=word:
            return
    query=None if observation else END.sub('',raw.pop().lower())
    owners={}
    group=None
    noun=None
    role=''
    changes=[]
    history=[]
    for original in raw:
        line=original.lower()
        if sequence:=re.match(r'^(first|second|third|fourth|fifth),? ',line):
            if ('first','second','third','fourth','fifth').index(sequence[1])!=len(changes):
                return
        line=PREFIX.sub('',line)
        if not owners and group is None and (declared:=parse_group(line)):
            group,noun=declared
            continue
        if not owners and ': ' in line:
            intro,_,line=line.partition(': ')
            if frame:=re.fullmatch(r'they (?:are |have |are each |each have |each hold |each carry )(?:holding |carrying )?(?:a |an )?(\w+)',intro):
                if not group or (noun and noun!=frame[1]):
                    return
                noun=frame[1]
            elif not re.fullmatch(r'(?:the )?(?:initial )?(?:assignments|pairs|positions|holdings|allocation)',intro):
                return
        if line.startswith('they ') and len(owners)==2 and not changes:
            line=' and '.join(owners)+line[4:]
        if m:=re.fullmatch(rf'{ACTOR} and {ACTOR} {EXCHANGE}(?: (?:their )?{VALUE})?',line):
            a,b,label=m.groups()
            if a==b or not all(x in owners and matches(label,owners[x],role) for x in (a,b)):
                return
            event=Change('swap',a,b,owners[a])
        elif m:=re.fullmatch(rf'{ACTOR} {EXCHANGE} (?:their |his |her )?{VALUE} with {ACTOR}',line):
            a,label,b=m.groups()
            if a==b or not all(x in owners and matches(label,owners[x],role) for x in (a,b)):
                return
            event=Change('swap',a,b,owners[a])
        elif event:=transfer(line,verbs):
            a,b,item=event.sender,event.recipient,event.item
            if item=='it' and changes and changes[-1].kind=='give' and changes[-1].recipient==a:
                item=changes[-1].item
                event=Change('give',a,b,item)
            if (a==b or {a,b}&INVALID or b in owners or b in owners.values() or role!='item' or
                    owners.get(a)!=item or (group and b not in group)):
                return
        else:
            if changes:
                return
            for clause in re.split(r', (?:and )?| and ',line):
                m=re.fullmatch(rf'{ACTOR} ({ASSIGN}) {ART}{VALUE}',clause)
                if not m:
                    return
                a,verb,item=m.groups()
                if (a in INVALID or set(item.split())&INVALID or a in owners or item in owners.values()
                        or a in owners.values() or item in owners or item==a or len(owners)>=12):
                    return
                kind='partner' if verb.endswith(' with') and verb not in ('starts with','begins with') else 'item'
                if role and kind!=role:
                    return
                role=kind
                owners[a]=item
            continue
        if not changes:
            if group and (group!=set(owners) or any(not matches(noun,v,role) for v in owners.values())):
                return
            history.append(owners.copy())
        if event.kind=='swap':
            owners[a],owners[b]=owners[b],owners[a]
        else:
            owners[b]=owners.pop(a)
        changes.append(event)
        history.append(owners.copy())
    if not changes:
        return
    if observation:
        return changes[-1]
    return resolve(query,history,changes,role,issues)


# ------------------------=
# FUNC: resolve
# DESC: Select the requested transition, owner or participant and reject nonunique references.
# ------------------=
def resolve(query,history,changes,role,issues=None):
    state=history[-1]
    q=query
    if m:=re.fullmatch(r'(?:after|following) (?:the )?(first|second|third|fourth|fifth|last) (trade|exchange|swap|transfer),? (.+)',q):
        rank=('first','second','third','fourth','fifth','last').index(m[1])+1
        if m[1]=='last':
            rank=len(changes)
        if rank>len(changes) or any((e.kind=='give')!=(m[2]=='transfer') for e in changes):
            return
        state=history[rank]
        history=history[:rank+1]
        changes=changes[:rank]
        q=m[3]
    value=None
    if m:=re.fullmatch(rf'who (?:held|owned|had|carried) {ART}{REFERENT} (?:just |immediately )?before {ACTOR}',q):
        previous=[a for before,after in zip(history,history[1:]) if after.get(m[2])==m[1] and
                  before.get(m[2])!=m[1] for a,v in before.items() if v==m[1]]
        if len(previous)==1:
            value=previous[0]
        elif len(previous)>1 and issues is not None:
            issues.append('ambiguous_handoff')
    elif m:=re.fullmatch(rf'what did {ACTOR} (?:give|pass|hand) (?:to )?{ACTOR}',q):
        answers={e.item for e in changes if e.kind=='give' and (e.sender,e.recipient)==m.groups()}
        if len(answers)==1:
            value=answers.pop()
        elif answers and issues is not None:
            issues.append('ambiguous_handoff')
    elif m:=re.fullmatch(rf'(?:who did {ACTOR} (?:give|pass|hand) {ART}{REFERENT} to|to whom did {ACTOR} (?:give|pass|hand) {ART}{VALUE})',q):
        answers={e.recipient for e in changes if e.kind=='give' and
                 (e.sender,e.item)==(m[1] or m[3],m[2] or m[4])}
        if len(answers)==1:
            value=answers.pop()
        elif answers and issues is not None:
            issues.append('ambiguous_handoff')
    elif m:=re.fullmatch(rf'who (?:now )?(has|holds|carries|owns|is holding|is carrying|is paired with|is dancing with) {ART}{VALUE}',q):
        if m[1].endswith(' with')==(role=='partner'):
            value=next((a for a,v in state.items() if v==m[2]),None)
    elif m:=re.fullmatch(rf'who (gave|handed|passed|received) {ART}{REFERENT}(?: (to|from) {ACTOR})?',q):
        inbound=m[1]=='received'
        if m[3] and (m[3]=='from')!=inbound:
            return
        people={e.recipient if inbound else e.sender for e in changes if e.kind=='give'
                and e.item==m[2] and (not m[4] or (e.sender if inbound else e.recipient)==m[4])}
        if len(people)==1:
            value=people.pop()
        elif len(people)>1 and issues is not None:
            issues.append('ambiguous_handoff')
    elif m:=re.fullmatch(rf"(?:who|what|which {ACTOR}) (?:does|is|was|did) {ACTOR} (?:now )?(have|hold|carry|own|holding|carrying|paired with|dancing with|partnered with)(?: now)?",q):
        item=state.get(m[2])
        if item and matches(m[1],item,role) and m[3].endswith(' with')==(role=='partner'):
            value=item
    elif m:=re.fullmatch(rf"{ACTOR}(?:'s {ACTOR} is| (has|holds|is holding|is paired with|is dancing with))(?: the| a| an)?",q):
        item=state.get(m[1])
        if item and matches(m[2],item,role) and (not m[3] or m[3].endswith(' with')==(role=='partner')):
            value=item
    if value:
        proof=tuple((e.kind,e.sender,e.recipient,e.item) for e in changes)
        return Finding(value,'bound_events',proof)


# ------------------------=
# FUNC: custody
# DESC: Keep immutable handoff evidence separate from current possession in multi-item narratives.
# ------------------=
def custody(stem,verbs,issues):
    if (not verbs or not isinstance(stem,str) or not 4<=len(stem)<=1536 or not stem.isascii()
            or not stem.isprintable() or UNSAFE.search(stem) or not stem.endswith('?') or '?' in stem[:-1]):
        return
    parts=re.split(r'[.;] +',' '.join(stem[:-1].split()))
    if not 2<=len(parts)<=26 or HEDGE.search(stem.lower()):
        return
    query=parts.pop().lower()
    if not re.match(r'(?:who |what did |to whom )',query):
        return
    roles={}
    held={}
    log=[]
    for row in parts:
        if len(row)>384:
            return
        line=re.sub(r'^(?:then|next|later|afterwards|finally),? ','',row.lower())
        if event:=transfer(line,verbs):
            a,b,item=event.sender,event.recipient,event.item
            if a==b or held.get(item,a)!=a:
                return
            held[item]=b
            log.append(event)
            bindings=((a,'person'),(b,'person'),(item,'item'))
        elif m:=re.fullmatch(rf'{ACTOR} ({PICK}|{DROP}) {ART}{REFERENT}(?: there)?',line):
            a,action,item=m.groups()
            if re.fullmatch(PICK,action):
                if held.get(item) is not None:
                    return
                held[item]=a
            else:
                if held.get(item)!=a:
                    return
                held[item]=None
            bindings=((a,'person'),(item,'item'))
        elif m:=re.fullmatch(rf'{ACTOR} (?:{MOVE}) {ART}{ACTOR}',line):
            bindings=((m[1],'person'),(m[2],'place'))
        elif m:=re.fullmatch(rf'{ACTOR} (?:has|holds|held|carries|is holding) {ART}{VALUE}',line):
            if held.get(m[2],m[1])!=m[1]:
                return
            held[m[2]]=m[1]
            bindings=((m[1],'person'),(m[2],'item'))
        else:
            return
        for name,kind in bindings:
            if set(name.split())&INVALID or roles.setdefault(name,kind)!=kind:
                return
    if not log or len(roles)>48:
        return
    spellings={}
    for word in re.findall(r'\b[A-Za-z][A-Za-z0-9_]*\b',stem):
        k=word.lower()
        if k in roles and spellings.setdefault(k,word)!=word:
            return
    # Query the event log directly. Never invert the entire item map, since
    # the same person may have several objects or may have left one behind.
    if m:=re.fullmatch(rf'who (?:now )?(?:has|holds|carries|is holding|is carrying) {ART}{VALUE}',query):
        if actor:=held.get(m[1]):
            return Finding(actor,'custody',tuple((e.kind,e.sender,e.recipient,e.item) for e in log))
        return
    if ' before ' not in query:
        return resolve(query,[{}],log,'item',issues)


class EventReader(Integrated):
    # ------------------------=
    # FUNC: __init__
    # DESC: Compile the authenticated projections once and keep each event history request-local.
    # ------------------=
    def __init__(self,reader,rules,*args,**kwargs):
        super().__init__(reader,rules,*args,**kwargs)
        self.verbs=transfer_roles(rules) if not self.literal else frozenset()

    # ------------------------=
    # FUNC: respond
    # DESC: Acknowledge a retained anaphor only when its topic has a complete, consistent event history.
    # ------------------=
    def respond(self,text):
        response=super().respond(text)
        if (isinstance(text,str) and text.endswith('.') and response.get('route')=='clarify'
                and response.get('reason')=='ambiguous_or_incomplete' and self.runtime.memory):
            context=self.runtime.contexts.get(self.runtime.session.active)
            if context and context.endswith(text) and not HEDGE.search(context.lower()):
                event=event_answer(context,self.verbs,observation=True)
                if event:
                    return dict(called=True,route='context',reason='bound_event',
                                event=vars(event),reply='Understood.')
        return response

    # ------------------------=
    # FUNC: ground
    # DESC: Preserve earlier interpretations and expose only complete event proofs to the caller.
    # ------------------=
    def ground(self,stem):
        proof,audit=super().ground(stem)
        if proof or audit.get('issue')=='contradiction':
            return proof,audit
        finding=ordered_scene(stem,self.taxonomy)
        if finding:
            return finding,dict(operation=finding.operation,reference=finding.support)
        issues=[]
        finding=event_answer(stem,self.verbs,issues)
        if not finding and not issues:
            finding=custody(stem,self.verbs,issues)
        if finding:
            return finding,dict(operation=finding.operation,events=finding.support)
        if issues:
            return None,dict(issue=issues[0],clarification='Which transfer do you mean?')
        return None,audit
