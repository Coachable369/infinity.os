"""Small type-safe semantic operations shared by open and constrained responses."""
import re
from semantic_scene import Result,unique
from semantic_roles import WORD,ART

# ------------------------=
# FUNC: combine
# DESC: Interpret arithmetic events as reversible affine operations on one quantity.
# ------------------=
def combine(parts):
    a,b=1,0
    operand=None
    subject=None
    steps=[]
    for clause in parts[:-1]:
        s=clause.lower()
        if m:=re.fullmatch(r'(?:start(?:ing)? (?:at|with)|input(?: is)?|initial value(?: is)?) (-?\d{1,7})',s):
            if operand or steps:
                return
            operand=('in',int(m[1]))
            continue
        if m:=re.fullmatch(r'(?:end(?:s)? (?:at|with)|output(?: is)?|result(?: is)?|final value(?: is)?) (-?\d{1,7})',s):
            if operand:
                return
            operand=('out',int(m[1]))
            continue
        for piece in re.split(r',? (?:and then|and|then|followed by) ',s):
            p=re.sub(r'^(?:then |finally |next )','',piece)
            if m:=re.fullmatch(rf'{ART}({WORD}) ((?:adds|subtracts|multiplies|doubles|triples|decreases|increases|scales) .+)',p):
                if subject and m[1] not in (subject,'it'):
                    return
                subject=subject or m[1]
                p=m[2]
            p=re.sub(r'\b(?:it|the (?:input|sum|number|answer|value|result|difference)|its (?:input|output|value))\b','x',p)
            if m:=re.fullmatch(r'(?:add|increase|subtract|decrease|multiply|scale)s?(?: x)?(?: by)? (-?\d{1,6})(?: (?:to|from) x)?',p):
                n=int(m[1])
                if p.startswith(('multiply','scale')):
                    scale,offset=n,0
                elif p.startswith(('subtract','decrease')):
                    scale,offset=1,-n
                else:
                    scale,offset=1,n
            elif m:=re.fullmatch(r'(double|triple|negate|quadruple)s?(?: x)?',p):
                scale,offset={'double':2,'triple':3,'negate':-1,'quadruple':4}[m[1]],0
            else:
                return
            a,b=a*scale,b*scale+offset
            steps.append((scale,offset))
            if len(steps)>12 or max(abs(a),abs(b))>10**12:
                return
    if not steps or not operand:
        return
    query=re.sub(r'^(?:what (?:is|was) |find |give |which )(?:the )?','',parts[-1].lower())
    mode,x=operand
    if mode=='in' and query in ('output','result','final number','final value','answer'):
        return Result(x*a+b,'affine',tuple(steps))
    if mode=='out' and query in ('input','original number','initial value','starting number'):
        if a and (x-b)%a==0:
            v=(x-b)//a
            if v*a+b==x:
                return Result(v,'inverse',tuple(steps))
        return Result(None,'inverse',issue='non_unique_or_nonintegral')

# ------------------------=
# FUNC: arrays
# DESC: Maintain a bounded explicit sequence under successive edits and queries.
# ------------------=
def arrays(parts):
    seq=[]
    history=[]
    for s in parts[:-1]:
        s=s.lower()
        if not seq and (m:=re.fullmatch(r'(list|reverse|sequence|queue|values|numbers)(?: is)?[: ]+([\w ,\-]+)',s)):
            seq=re.split('[ ,]+',m[2])
            if not 1<=len(seq)<=64 or not all(re.fullmatch(r'-?\w+',x) for x in seq):
                return
            if m[1]=='reverse':
                seq.reverse()
        elif seq and s in ('reverse','reverse it','reverse the list','reverse the sequence'):
            seq.reverse()
        elif seq and (m:=re.fullmatch(r'replace (\w+) (?:with|by) (\w+)',s)):
            if seq.count(m[1])!=1:
                return Result(None,'sequence',issue='ambiguous_update')
            seq[seq.index(m[1])]=m[2]
        elif seq and (m:=re.fullmatch(r'(?:swap|exchange) (?:positions?|slots?) (\d+) (?:and|with) (\d+)',s)):
            i,j=int(m[1])-1,int(m[2])-1
            if min(i,j)<0 or max(i,j)>=len(seq):
                return
            seq[i],seq[j]=seq[j],seq[i]
        else:
            return
        history.append(tuple(seq))
    query=parts[-1].lower()
    m=re.fullmatch(r'(?:(?:what|which) )?(?:(?:number|value|item|element) )?(?:now )?(?:(?:is |appears |occurs |occupies )?(?:(?:in|at) )?)(?:position|slot|place|number|index) (\d+)(?: (?:counting|starting) from (zero|one|0|1))?',query)
    if m and seq:
        if 'index' in query and not m[2]:
            return Result(None,'sequence',issue='index_base')
        i=int(m[1])-int(m[2] not in ('0','zero'))
        if 0<=i<len(seq):
            return Result(seq[i],'sequence',tuple(history))

# ------------------------=
# FUNC: classifications
# DESC: Evaluate explicit property restrictions over named classes with open-world exceptions.
# ------------------=
def classifications(parts):
    assignments=set()
    laws=[]
    for clause in parts[:-1]:
        s=clause.lower()
        if m:=re.fullmatch(rf'(?:every|each|all|any) ({WORD}) (?:is|are) (not )?({WORD})(?: (?:unless|except when) (?:it is |they are )?({WORD}))?',s):
            laws.append((m[1],m[3],not bool(m[2]),m[4]))
        elif m:=re.fullmatch(rf'{ART}({WORD}) is (not )?{ART}(?:({WORD}) )?({WORD})',s):
            a,neg,attr,kind=m.groups()
            if attr and (neg or not re.search(r' is (?:a|an|the) ',s)):
                return
            assignments.add((a,kind,not neg))
            if attr:
                assignments.add((a,attr,True))
        else:
            return
    if not assignments:
        return
    for _ in range(len(laws)):
        for cls,prop,value,exception in laws:
            for entity,typ,pos in tuple(assignments):
                if pos and typ==cls and (not exception or (entity,exception,False) in assignments):
                    assignments.add((entity,prop,value))
    if any((x,k,not v) in assignments for x,k,v in assignments):
        return Result(None,'attribute',issue='contradiction')
    query=parts[-1].lower()
    if m:=re.fullmatch(rf'is {ART}({WORD}) (not )?{ART}({WORD})',query):
        return unique((v!=bool(m[2]) for x,k,v in assignments if x==m[1] and k==m[3]),'attribute',sorted(assignments))
    if m:=re.fullmatch(rf'(?:which|who|what)(?: {WORD})? is {ART}({WORD})',query):
        return unique((x for x,k,v in assignments if v and k==m[1]),'attribute',sorted(assignments))
