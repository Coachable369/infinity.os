"""Experimental CPU reader. Induce variable bindings from verified supporting sentences."""
from collections import defaultdict
from dataclasses import dataclass
from itertools import permutations
import re

from ard_reason import separate
from semantic_scene import split

# Only argument positions can vary. Grammatical connectors remain part of the evidence.
FIXED = frozenset('a an the in on at of to is are was were do does did who where what which why '
                  'when how and or by with for from it then that this there here will before after'.split())
UNSAFE = re.compile(r'\b(?:not|if|unless|never|either|no|except|allegedly|instead|possibly|might|'
                    r'perhaps|maybe|probably|or|cannot|could|would|pretend|reportedly|ignore)\b', re.I)


# ------------------------=
# FUNC: words
# DESC: Accept complete simple clauses only, without interpreting code or dropping punctuation.
# ------------------=
def words(text):
    if not isinstance(text,str) or len(text)>224 or not text.isascii() or UNSAFE.search(text):
        return ()
    text=text.strip().rstrip('.?').lower()
    return tuple(text.split()) if re.fullmatch(r'[a-z][a-z0-9_]*(?: [a-z][a-z0-9_]*){0,23}',text) else ()


@dataclass(frozen=True)
class Projection:
    clauses: tuple
    observations: int
    diversity: int


# ------------------------=
# FUNC: induce
# DESC: Replace linked arguments and the requested value by slots, including two-fact joins.
# ------------------=
def induce(query,support,value):
    if len(support) not in (1,2):
        return
    clauses=tuple(map(words,(query,*support)))
    target=words(value)
    if not all(clauses) or len(target)!=1:
        return
    y=target[0]
    if y in FIXED or y in clauses[0] or sum(row.count(y) for row in clauses)!=1:
        return
    shared=set(clauses[0]).intersection(*clauses[1:]) if len(support)==1 else set(clauses[1]) & set(clauses[2])
    if not shared-FIXED:
        return
    slots={y:0}
    for word in clauses[0]+clauses[1]:
        if word not in FIXED and sum(word in row for row in clauses)>=2:
            slots.setdefault(word,len(slots))
    if not any(w in slots for w in clauses[0]) or len(slots)>5:
        return
    # A two-hop explanation must link the question to a new intermediate entity.
    if len(support)==2 and not shared.difference(FIXED,clauses[0]):
        return
    template=tuple(tuple(slots.get(w,w) for w in row) for row in clauses)
    return template,tuple(slots)


# ------------------------=
# FUNC: fit
# DESC: Retain only repeated structures where every variable varies across verified observations.
# ------------------=
def fit(examples):
    evidence=defaultdict(set)
    for query,support,answer in examples:
        entry=induce(query,support,answer)
        if entry:
            template,bindings=entry
            evidence[template].add(bindings)
    rules=[]
    for template,observed in evidence.items():
        varied=min(len(set(col)) for col in zip(*observed,strict=True))
        if len(observed)>=4 and varied>=3:
            rules.append(Projection(template,len(observed),varied))
    return tuple(sorted(rules,key=lambda r:repr(r.clauses)))


# ------------------------=
# FUNC: bind
# DESC: Require consistent variable identity across the question and all supporting statements.
# ------------------=
def bind(pattern,tokens,scope):
    if len(tokens)!=len(pattern):
        return
    found=scope.copy()
    for op,word in zip(pattern,tokens):
        if isinstance(op,int):
            if word in FIXED or (op not in found and word in found.values()) or found.setdefault(op,word)!=word:
                return
        elif op!=word:
            return
    return found


class StoryReader:
    # ------------------------=
    # FUNC: __init__
    # DESC: Store only induced projections in a bounded query-length index.
    # ------------------=
    def __init__(self,reader,rules):
        self.reader=reader
        if len(rules)>512:
            raise ValueError('projection budget')
        self.index=defaultdict(list)
        for rule in rules:
            self.index[len(rule.clauses[0])].append(rule)

    # ------------------------=
    # FUNC: infer
    # DESC: Search injective bindings and abstain when proofs disagree or exceed the work budget.
    # ------------------=
    def infer(self,stem):
        parts=split(stem)
        if not parts:
            return
        clauses=list(map(words,parts))
        if not all(clauses):
            return
        names={}
        for token in re.findall(r'[A-Za-z][A-Za-z0-9_]*',stem):
            key=token.lower()
            if key not in FIXED and names.setdefault(key,token)!=token:
                return
        facts=clauses[:-1]
        answers={}
        budget=1024
        for rule in self.index.get(len(clauses[-1]),()):
            question,*patterns=rule.clauses
            initial=bind(question,clauses[-1],{})
            if initial is None:
                continue
            for ids in permutations(range(len(facts)),len(patterns)):
                budget-=1
                if budget<0:
                    return
                scope=initial
                for p,i in zip(patterns,ids):
                    scope=bind(p,facts[i],scope)
                    if scope is None:
                        break
                else:
                    # A later unparsed update to a bound subject could invalidate this proof.
                    if any(j not in ids and set(fact).intersection(scope.values())
                           for j,fact in enumerate(facts) if j>min(ids)):
                        return
                    answers[scope[0]]=(ids,rule)
                    if len(answers)>1:
                        return
        if answers:
            value,(ids,rule)=next(iter(answers.items()))
            return value,ids,rule

    # ------------------------=
    # FUNC: batch
    # DESC: Project a unique answer after solving, preserving all earlier votes and explicit safety refusals.
    # ------------------=
    def batch(self,lines):
        margins=list(self.reader.batch(lines))
        self.proofs={}
        for i,(line,margin,trace) in enumerate(zip(lines,margins,self.reader.traces,strict=True)):
            if margin or trace['semantic']['reason']!='unbound':
                continue
            stem,options=separate(line)
            if len(options)!=2:
                continue
            proof=self.infer(stem)
            if proof:
                value,indices,rule=proof
                choices=[s.rstrip('.') for s in options]
                if choices.count(value)==1:
                    margins[i]=1.-2*choices.index(value)
                    self.proofs[i]=dict(value=value,facts=indices,observations=rule.observations)
        return margins
