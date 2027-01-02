"""Opt-in, answer-independent grounding of bounded prose in the experimental reader."""
import re

from discourse_state import Finding
from event_binding import EventReader, EXCHANGE
from operation_math import CARD
from prose_order import ordering, Ordering, NP
from prose_scene import available, calendar, collection, interval
from semantic_roles import ART, WORD
from semantic_state import singular
from sentence_inference import UNSAFE
from verified_state import unique_choice


# ------------------------=
# FUNC: assignments
# DESC: Resolve typed assignments and explicit permutations, separating framing from state changes.
# ------------------=
def assignments(text):
    if ':' not in text or not re.search(rf'\b{EXCHANGE}\b',text):
        return
    parts=re.split(r'[.;] +',text.rstrip('?.'))
    if not 3<=len(parts)<=26:
        return
    q=re.sub(r'^(?:finally|now|afterwards|at the end(?: of (?:the |a )?\w+)?),? ','',parts.pop())
    actors=set()
    if ':' not in parts[0]:
        roster=re.fullmatch(rf'({WORD}(?:(?:, |, and | and ){WORD}){{1,11}}) are (.+)',parts.pop(0))
        if not roster or not re.fullmatch(
                rf'(?:playing {ART}{NP}|on the same team(?: in {ART}{NP})?|{WORD} at {ART}{NP}|'
                rf'{WORD}(?: and {NP})? who (?:sometimes |occasionally )?{EXCHANGE} {WORD}|{WORD})',roster[2]):
            return
        names=re.split(r', (?:and )?| and ',roster[1])
        actors=set(names)
        if len(actors)!=len(names):
            return
    intro,sep,body=parts.pop(0).partition(': ')
    intro=re.sub(r'^(?:initially|at the (?:start|beginning)(?: of (?:a |the )?\w+)?),? ','',intro)
    schema=re.fullmatch(r'(?:they (?:are )?each (?:are |have |buy |receive |hold |carry |holding |carrying |assigned to |assigned )?(?:a |an |one )?(?:new )?|(?:initial )?)(\w+)',intro)
    if not sep or not schema:
        return
    kind=singular(schema[1])
    state={}
    record=[]
    verbs=set()
    for clause in re.split(r', (?:and )?| and ',body):
        m=re.fullmatch(rf'({WORD}) (is dancing with|is paired with|is playing|gets|receives|has|holds|is holding|is assigned to) ([a-z0-9-]+(?: [a-z0-9-]+){{0,6}})',clause)
        if not m or m[1] in state or len(state)>=12:
            return
        actor,verb,item=m.groups()
        if re.search(r'\b(?:not|no|never|or|and|except|unless|if|before|after|instead|maybe)\b',item):
            return
        if verb not in ('gets','receives'):
            item=re.sub(r'^(a|an|the) ','',item)
        verbs.add(verb)
        state[actor]=item
    if (actors and actors!=set(state)) or len(verbs)!=1 or len(state)<2 or len(set(state.values()))!=len(state):
        return
    record.append(tuple(state.items()))
    for raw in parts:
        if len(record)==1 and (frame:=re.fullmatch(
                rf'(?:as (?:the |a )?{WORD} (?:progresses|proceeds)|throughout the {WORD}), '
                rf'(?:pairs of {WORD}|the {WORD}|they) (?:(?:often|occasionally|sometimes) )?'
                rf'(?:{EXCHANGE}|start trading(?: around)?) (?:their |the )?(?:new )?({WORD})',raw)):
            if singular(frame[1])!=kind:
                return
            continue
        m=re.fullmatch(rf'(?:(first|second|third|then|next|finally|last),? )?({WORD}) and ({WORD}) {EXCHANGE}(?: (?:their )?({WORD}))?',raw)
        if not m:
            return
        rank,a,b,label=m.groups()
        if (a==b or a not in state or b not in state or label and singular(label)!=kind
                or rank in ('first','second','third') and ('first','second','third').index(rank)+1!=len(record)
                or rank in ('finally','last') and raw!=parts[-1]):
            return
        state[a],state[b]=state[b],state[a]
        record.append((a,b))
    if len(record)<2:
        return
    verb=next(iter(verbs))
    role='is paired with' if verb=='is paired with' else verb if verb in ('is playing','is dancing with','is assigned to') else 'has'
    m=re.fullmatch(rf'({WORD}) {role}(?: the| a| an)?',q)
    if not m and role=='has':
        m=re.fullmatch(rf'(?:what|which {re.escape(kind)}) does ({WORD}) (?:have|hold|own)(?: now)?',q)
    if not m and role!='has':
        m=re.fullmatch(rf'(?:who|what|which {re.escape(kind)}) is ({WORD}) {role[3:]}(?: now)?',q)
    if m and m[1] in state:
        return Finding(state[m[1]],'assignment_history',tuple(record))


# ------------------------=
# FUNC: interpret
# DESC: Require a closed and supported problem before attempting any comparison with labels.
# ------------------=
def interpret(stem,taxonomy):
    if (not isinstance(stem,str) or not 4<=len(stem)<=1536 or not stem.isascii() or
            not stem.isprintable() or UNSAFE.search(stem)):
        return
    text=' '.join(stem.lower().split())
    if re.search(r'\b(?:maybe|perhaps|unless|never|possibly|allegedly|might|probably|pretends?|claims?)\b',text):
        return
    if text.count('?')>1:
        return available(text)
    if not re.search(r'\b(?:if|not|neither|nor|except|without|either|no|or)\b',text):
        if result:=ordering(text) or available(text) or calendar(text) or assignments(text):
            return result
    return collection(text,taxonomy)


# ------------------------=
# FUNC: choose
# DESC: Require exactly one supported answer. For ranked claims also require the other to be refuted.
# ------------------=
def choose(model,options):
    labels=[s.lower().removesuffix('.').strip() for s in options]
    if not model or len(labels)!=2 or not all(labels):
        return
    if isinstance(model,Ordering):
        valid=[model.entails(s) for s in labels]
        if valid in ([True,False],[False,True]):
            return 1. if valid[0] else -1.
        return
    if model.operation=='available_window':
        times=[interval(s) for s in labels]
        if None not in times and times.count(model.support[-1])==1:
            return 1. if times[0]==model.support[-1] else -1.
        return
    if model.operation=='attribute_count':
        labels=[str(CARD.get(s,s)) for s in labels]
    if model.operation=='assignment_history':
        labels=[s.removeprefix('the ') for s in labels]
        matches=[s==model.value.removeprefix('the ') for s in labels]
        if sum(matches)==1:
            return 1. if matches[0] else -1.
        return
    return unique_choice(model,labels)


class ProseReader(EventReader):
    # ------------------------=
    # FUNC: ground_choices
    # DESC: Keep one model per request, including incomplete orders with verifiable constraints.
    # ------------------=
    def ground_choices(self,stem):
        proof,audit=super().ground(stem)
        if proof or audit.get('issue')=='contradiction' or audit.get('clarification'):
            return proof,audit
        model=interpret(stem,self.taxonomy)
        if model:
            return model,dict(operation=model.operation,support=model.constraints if isinstance(model,Ordering) else model.support)
        return None,audit

    # ------------------------=
    # FUNC: ground
    # DESC: Expose an open response only for a resolved question.
    # ------------------=
    def ground(self,stem):
        result,audit=self.ground_choices(stem)
        return (None if isinstance(result,Ordering) else result),audit

    # ------------------------=
    # FUNC: compare_choices
    # DESC: Interpret typed alternatives against the same grounded state.
    # ------------------=
    def compare_choices(self,proof,options):
        return choose(proof,options)
