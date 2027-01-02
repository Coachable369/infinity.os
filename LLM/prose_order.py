"""Small finite order models. Constraints are derived without seeing response choices."""
from dataclasses import dataclass
from functools import lru_cache
import re

from operation_math import CARD,ORD
from semantic_roles import ART,WORD
from discourse_state import Finding

NP=rf'{WORD}(?: {WORD}){{0,3}}'
RANK='|'.join(ORD)
# Every axis has a named start and end. Do not conflate different dimensions.
AXES={
    'place':('first','last','above','below'),
    'horizontal':('leftmost','rightmost','left of','right of'),
    'age':('oldest','newest','older than','newer than'),
    'cost':('most expensive','least expensive','more expensive than','less expensive than'),
    'height':('tallest','shortest','taller than','shorter than'),
    'speed':('fastest','slowest','faster than','slower than'),
    'size':('largest','smallest','larger than','smaller than'),
    'time':('earliest','latest','earlier than','later than')
}


# ------------------------=
# FUNC: identify
# DESC: Resolve definite descriptions only inside a closed set of unique names.
# ------------------=
def identify(phrase,names):
    clean=phrase.removeprefix('the ')
    return names.index(clean) if clean in names else None


# ------------------------=
# FUNC: predicate
# DESC: Bind a comparison or an absolute rank to its participant and direction.
# ------------------=
def predicate(text,names):
    text=text.strip().removesuffix('.')
    m=re.fullmatch(rf'({NP}(?: {WORD})?) (?:is|was|finished|placed|ranked|came|sits|stands) (.+)',text)
    if not m or (i:=identify(m[1],names)) is None:
        return
    desc=m[2].removeprefix('the ').replace('-',' ')
    desc=re.sub(r'^to the (?=(?:left|right) of )','',desc)
    desc=re.sub(r'^(?:furthest|farthest) (left|right)$',r'\1most',desc)
    desc=desc.replace('most recent','newest').replace('youngest','newest')
    if relative:=re.fullmatch(rf'({RANK}) from the (left|right)',desc):
        pos=ORD.index(relative[1])
        return 'horizontal',i,'at',pos if relative[2]=='left' else len(names)-1-pos
    for axis,(start,end,ahead,behind) in AXES.items():
        for direction,word in enumerate((ahead,behind)):
            if desc.startswith(word+' '):
                j=identify(desc[len(word)+1:],names)
                if j is not None and i!=j:
                    return axis,i,'after' if direction else 'before',j
                return
        for reverse,word in enumerate((start,end)):
            if at:=re.fullmatch(rf'(?:({RANK}) (?:to )?)?{word}',desc):
                pos=ORD.index(at[1]) if at[1] else 0
                return axis,i,'at',len(names)-1-pos if reverse else pos
    if desc in ORD:
        return 'place',i,'at',ORD.index(desc)


# ------------------------=
# FUNC: solve
# DESC: Propagate rank and precedence constraints over reachable prefixes, retaining every valid placement.
# ------------------=
def solve(n,constraints):
    if not 2<=n<=10 or not constraints or len({r[0] for r in constraints})!=1:
        return
    full=(1<<n)-1
    allowed=[full]*n
    needs=[0]*n
    for _,i,op,j in constraints:
        if not 0<=j<n:
            return
        if op=='at':
            allowed[i]&=1<<j
        elif op=='before':
            needs[j]|=1<<i
        else:
            needs[i]|=1<<j
    positions=[0]*n
    earlier=[0]*n

    # ------------------------=
    # FUNC: feasible
    # DESC: Record a placement only when the remaining suffix admits at least one completion.
    # ------------------=
    @lru_cache(maxsize=1024)
    def feasible(used):
        if used==full:
            return True
        rank=1<<used.bit_count()
        found=False
        for i in range(n):
            if used>>i&1 or needs[i]&~used or not allowed[i]&rank:
                continue
            if feasible(used|1<<i):
                positions[i]|=rank
                earlier[i]|=used
                found=True
        return found

    if feasible(0):
        return tuple(positions),tuple(earlier)


@dataclass(frozen=True)
class Ordering:
    operation='rank_entailment'
    names:tuple
    constraints:tuple
    positions:tuple
    earlier:tuple

    # ------------------------=
    # FUNC: entails
    # DESC: Check whether every complete order entails, excludes or leaves a statement open.
    # ------------------=
    def entails(self,claim):
        rule=predicate(claim,self.names)
        if not rule or self.constraints[0][0]!=rule[0]:
            return
        _,i,op,j=rule
        if op=='at':
            if not 0<=j<len(self.names):
                return
            if self.positions[i]==1<<j:
                return True
            if not self.positions[i]>>j&1:
                return False
        else:
            if op=='after':
                i,j=j,i
            if not self.earlier[i]>>j&1:
                return True
            if not self.earlier[j]>>i&1:
                return False

    # ------------------------=
    # FUNC: answer
    # DESC: Project a unique name for an open rank query or report an established position.
    # ------------------=
    def answer(self,question):
        if query:=re.fullmatch(r'(?:who|what|which \w+) (is|was|finished|placed|ranked|came|sits|stands) (.+)',question):
            matches=[name for name in self.names if self.entails(name+' '+query[1]+' '+query[2])]
            if len(matches)==1:
                return Finding(matches[0],'rank_identity',self.constraints)
        if query:=re.fullmatch(rf'(?:what (?:rank|position) did ({NP}) finish in|what is the rank of ({NP}))',question):
            i=identify(query[1] or query[2],self.names)
            if i is not None and self.positions[i].bit_count()==1:
                return Finding(ORD[self.positions[i].bit_length()-1],'rank_position',self.constraints)


# ------------------------=
# FUNC: ordering
# DESC: Parse an explicit entity roster and require a complete account of each substantive clause.
# ------------------=
def ordering(text):
    if ':' not in text or not 1<=text.count(':')<=2:
        return
    parts=re.split(r'[.;] +',text.rstrip('?.'))
    question=parts.pop() if text.endswith('?') else ''
    if not 2<=len(parts)<=30:
        return
    # Discourse framing may describe the task, never extra facts about the participants.
    while parts and ':' not in parts[0]:
        header=parts.pop(0)
        if not re.fullmatch(r'(?:the (?:following )?(?:paragraphs?|sentences?|statements?|descriptions?|facts?|clues?) (?:each )?(?:describe|describes|are|give|gives) [a-z ]{1,100}|consider the following [a-z ]{1,50})',header):
            return
        if not re.search(r'\b(?:order|ranking|consistent|arrangement|clues|facts)\b',header):
            return
    if not parts:
        return
    lead,_,items=parts.pop(0).partition(': ')
    m=re.fullmatch(rf'(?:(?:in|on|at|during) {ART}{NP}, )?(?:there (?:are|were) )?(?:(\w+) )?({WORD})',lead)
    if not m:
        return
    names=tuple(re.sub(r'^(?:the|a|an) ','',x) for x in re.split(r', (?:and )?| and ',items))
    if (not 2<=len(names)<=10 or len(set(names))!=len(names) or
            any(not re.fullmatch(NP,x) for x in names)):
        return
    if m[1] and m[1]!='the' and CARD.get(m[1],m[1]) not in (len(names),str(len(names))):
        return
    if any(re.search(r'\b'+re.escape(name)+r'\b',lead) for name in names):
        return
    constraints=tuple(predicate(clause,names) for clause in parts)
    if not all(constraints) or not (solution:=solve(len(names),constraints)):
        return
    model=Ordering(names,constraints,*solution)
    return model.answer(question) if question else model
