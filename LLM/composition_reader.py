"""Opt-in bounded reasoning over ordered state, quantities and linked observations."""
from fractions import Fraction
from itertools import zip_longest
import re

from ard_reason import separate
from discourse_state import Finding
from operation_graph import W,compare,measure,relational,circuit
from operation_math import WORD,ORD,affine,expression,number,physical,quantities
from relation_reader import Relational
from sentence_inference import UNSAFE

HEADINGS=('north','east','south','west')
RETURN='if you follow these instructions, do you return to the starting point? '


# ------------------------=
# FUNC: navigate
# DESC: Integrate motion in the actor's local frame, distinguishing turns from translation.
# ------------------=
def navigate(s):
    returning=s.startswith(RETURN)
    s=s.removeprefix(RETURN).removeprefix('always face forward. ')
    parts=re.split(r'\. |,? then | and (?=turns? )',s)
    if len(parts)>40: return
    angle=x=y=0
    if not returning:
        m=re.fullmatch(rf'(?:{WORD} )?(?:faces|starts facing|facing) (north|east|south|west)',parts.pop(0))
        if not m or not parts or parts.pop() not in ('facing','which direction now','which way','final heading'):
            return
        angle=HEADINGS.index(m[1])
    for line in parts:
        if m:=re.fullmatch(r'(?:turns? )?(left|right|around)(?: (\d+)(?: quarter turns?)?)?',line):
            angle=(angle+{'left':-1,'right':1,'around':2}[m[1]]*int(m[2] or 1))%4
        elif m:=re.fullmatch(r'take (\d+) steps?(?: (forward|backward|left|right))?',line):
            d=(angle+{None:0,'forward':0,'backward':2,'left':-1,'right':1}[m[2]])%4
            x+=int(m[1])*(0,1,0,-1)[d]
            y+=int(m[1])*(1,0,-1,0)[d]
        else: return
    if parts:
        return (x,y)==(0,0) if returning else HEADINGS[angle]


# ------------------------=
# FUNC: sequence
# DESC: Apply ordered edits, bijective permutations, queue merges and parity transitions.
# ------------------=
def sequence(facts,q):
    data=None
    for line in facts:
        if data and line in ('reverse it','reverse'):
            data.reverse()
        elif m:=re.fullmatch(r'(list|reverse|the sequence is) ([-\w, ]+)',line):
            if data is not None: return
            data=m[2].replace(',',' ').split()
            if m[1]=='reverse': data.reverse()
        elif data and (m:=re.fullmatch(r'replace ([-\w]+) (?:by|with) ([-\w]+)',line)):
            if data.count(m[1])!=1: return
            data[data.index(m[1])]=m[2]
        elif m:=re.fullmatch(r'alternate queues ([\d ]+) and ([a-z ]+), starting with (numbers|names)',line):
            if data is not None: return
            queues=[m[1].split(),m[2].split()]
            if m[3]=='names': queues.reverse()
            data=[v for pair in zip_longest(*queues) for v in pair if v]
        else:
            data=None
            break
    if data:
        if m:=re.fullmatch(r'(?:value at position|what now occupies slot|(?:what|which) value is number|what is at position) (\d+)(?: counting from one)?',q):
            pos=int(m[1])
        elif q.endswith(' output'):
            pos=ORD.index(q.split()[0])+1
        else: return
        if 0<pos<=len(data): return data[pos-1]
    if len(facts)==2 and facts[0]=='apply the same slot permutation' and q.startswith('what does ') and q.endswith(' become'):
        a,b=[part.split() for part in facts[1].split(' becomes ')]
        values=q[10:-7].split()
        if len(a)==len(set(a))==len(values)<=64 and sorted(a)==sorted(b):
            return ' '.join(values[a.index(t)] for t in b)
    if q=='final state' and (m:=re.fullmatch(rf'{WORD} toggles on each (odd|even) signal\. initially (on|off)\. signals ([\d ]+)','. '.join(facts))):
        flips=sum(int(v)%2==(m[1]=='odd') for v in m[3].split())
        return 'on' if (m[2]=='on')^bool(flips%2) else 'off'


# ------------------------=
# FUNC: propositions
# DESC: Resolve explicit exceptions, quantified exclusions and revised recipient roles.
# ------------------=
def propositions(s):
    if m:=re.fullmatch(rf'some {W} are {W}\. no \2 (?:is|are) {W}\. must some \1 be (outside|inside) \3',s):
        if len(set(m.groups()[:3]))==3: return m[4]=='outside'
    if m:=re.fullmatch(rf'lesson: all {W} {W} except {W} ones which are silent\. {W} is an? {W} \1\. does \4 \2',s):
        if m[2] in ('ring','sing','sound','chime','buzz'):
            if m[3]==m[5]: return False
            colors={'red','orange','yellow','green','blue','purple','white','black'}
            if {m[3],m[5]}<=colors: return True
    if m:=re.fullmatch(rf'{W} sent {W} to {W}\. correction: {W}, not \3, was the destination\. who received \2',s):
        return m[4]
    if m:=re.fullmatch(rf'{W} lent {W} an? {WORD}(?: until {WORD} arrived)?\. who borrowed it',s):
        if m[1]!=m[2]: return m[2]


# ------------------------=
# FUNC: normalize
# DESC: Canonicalize scoped question operators and discard only isolated, explicitly irrelevant identifiers.
# ------------------=
def normalize(s):
    s=re.sub(r'^(?:unrelated|irrelevant) (?:tag|label|id|reference) \d+\. ','',s)
    s=re.sub(r'^verified example: ','lesson: ',s)
    s=s.replace(' exceeds the height of ',' is taller than ')
    s=s.replace(' took delivery of ',' received ')
    line,sep,query=s.rpartition('. ')
    query=re.sub(r'^is it necessary that ','must ',query)
    query=re.sub(r'^what number of ','how many ',query)
    query=re.sub(r'^what (?=has |is higher|side |loses |at first |initially )','which ',query)
    return line+sep+query.replace(' at first ',' initially ')


# ------------------------=
# FUNC: inventory
# DESC: Count only complete inventories with positive membership evidence for every included object.
# ------------------=
def inventory(s,taxonomy):
    m=re.fullmatch(r'i have ([a-z0-9, -]+)\. how many ([a-z -]+) do i have',s)
    if not m: return
    total=0
    entries=re.split(r', (?:and )?| and ',m[1])
    if len(entries)>24: return
    for entry in entries:
        count,_,item=entry.partition(' ')
        if not item or not re.fullmatch('[a-z -]+',item): return
        total+=1 if count in ('a','an') else number(count)
        if m[2] in ('objects','items','things'):
            if any(x in item.split() for x in ('dozen','pair','pairs','dozens','of')): return
        else:
            forms=[item]
            if item.endswith('s'): forms.append(item[:-1])
            if item.endswith('es'): forms.append(item[:-2])
            if item.endswith('ies'): forms.append(item[:-3]+'y')
            if not taxonomy or not any(taxonomy.member(x,m[2]) for x in forms): return
    return total


# ------------------------=
# FUNC: constraint
# DESC: Compile a nonunique completion into a predicate before reading the proposed witnesses.
# ------------------=
def constraint(s):
    if m:=re.fullmatch(r'(?:which|what) completes ([a-z]+) to make a palindrome',s):
        return Finding(m[1],'palindrome_prefix',(0,))
    if m:=re.fullmatch(r'only equal differences count\. pair (-?\d+):(-?\d+)\. (?:what|which) matches',s):
        return Finding(str(int(m[2])-int(m[1])),'directed_difference',(0,1))


# ------------------------=
# FUNC: accepts
# DESC: Test each witness in isolation, rejecting ambiguous direction and mixed interpretations.
# ------------------=
def accepts(proof,label):
    if proof.operation=='reported_claim' and ' had ' in proof.value and ' not ' not in proof.value:
        # A tense backshift can be undone when there is no other temporal anchor.
        return label in (proof.value,proof.value.replace(' had ',' ',1))
    if proof.operation=='palindrome_prefix':
        text=proof.value+label
        return bool(re.fullmatch('[a-z]+',label)) and text==text[::-1]
    if proof.operation=='directed_difference':
        m=re.fullmatch(r'(-?\d{1,12})\s*:\s*(-?\d{1,12})',label)
        return bool(m) and int(m[2])-int(m[1])==int(proof.value)
    return label==proof.value


# ------------------------=
# FUNC: compose
# DESC: Require a complete closed parse and derive a value without access to alternatives.
# ------------------=
def compose(stem,taxonomy=None,witnesses=False):
    if not stem or len(stem)>1536 or not stem.isascii() or not stem.isprintable():
        return
    s=' '.join(stem.lower().split()).rstrip('?. ')
    if UNSAFE.search(s.removeprefix(RETURN)) or re.search(r'\d{13}',s): return
    s=normalize(s)
    # Preserve reported speech as a proposition. Denial does not prove its converse.
    m=re.fullmatch(rf'{W} (denied|rejected|confirmed|asserted) that ({WORD} (?:had )?(?:not )?{WORD})\. (?:what|which) (?:claim|statement) did \1 (deny|reject|confirm|assert)',s)
    if m and (m[2] in ('denied','rejected'))==(m[4] in ('deny','reject')):
        return Finding(m[3],'reported_claim',(0,))
    if witnesses and (proof:=constraint(s)):
        return proof
    parts=re.split(r'[.;] ',s)
    if not s or len(parts)>40: return
    if s.startswith(RETURN):
        operations=[(navigate,(s,))]
    else:
        operations=[(expression,(s,)),(navigate,(s,)),(inventory,(s,taxonomy))]
        if len(parts)<=16:
            operations.extend((op,(parts[:-1],parts[-1])) for op in (sequence,measure,compare,circuit,relational))
            operations.extend((op,(s,)) for op in (quantities,physical,propositions))
            operations.append((affine,(parts,)))
    for op,args in operations:
        try:
            v=op(*args)
        except (ArithmeticError,ValueError,SyntaxError):
            continue
        if v is None: continue
        if type(v) is bool and op!=expression:
            v='yes' if v else 'no'
        if isinstance(v,Fraction) and v.denominator!=1:
            continue
        return Finding(str(v).lower(),'composition_'+op.__name__,tuple(range(len(parts))))


class Composed(Relational):
    exact_expressions=False

    # ------------------------=
    # FUNC: infer
    # DESC: Preserve all prior inferences and keep free-response composition separate from choice ranking.
    # ------------------=
    def infer(self,stem,reason=None):
        return super().infer(stem,reason) or (compose(stem,self.taxonomy) if reason is None else None)

    # ------------------------=
    # FUNC: batch
    # DESC: Resolve unbound stems once per batch, with no state shared across requests.
    # ------------------=
    def batch(self,lines):
        values=super().batch(lines)
        self.before_composition=values.copy()
        cache={}
        for i,(text,t) in enumerate(zip(lines,self.traces,strict=True)):
            committed=bool(values[i])
            if committed and not self.exact_expressions:
                continue
            if not committed and t['semantic']['reason'] not in ('case_collision','missing','unbound'):
                continue
            stem,opts=separate(text)
            if len(opts)!=2: continue
            if stem not in cache:
                cache[stem]=compose(stem,self.taxonomy,witnesses=True)
            finding=cache[stem]
            if not finding or committed and finding.operation!='composition_expression': continue
            labels=[s.rstrip('.').strip() for s in opts]
            supported=[accepts(finding,s) for s in labels]
            if not all(labels) or sum(supported)!=1: continue
            margin=1.-2*supported.index(True)
            if values[i]*margin>0: continue
            values[i]=margin
            t.update(final=values[i],changed=True,reading=vars(finding),reason='verified_composition')
            self.counts[finding.operation]+=1
        return values


class ProofFirst(Composed):
    """Diagnostic arm only. Allow closed numerical and Boolean proofs to challenge guesses."""
    exact_expressions=True
