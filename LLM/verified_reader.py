"""Opt-in semantic verification for the CPU quantity and passage readers."""
import re
from collections import defaultdict

from evidence_reader import BLOCK,STOP,align,frame,numbers,separate,terms
from quantity_reader import Quantitative
from sentence_inference import UNSAFE,pair,tokens
from discourse_state import Finding

# R0029 held-out training fold, reproduced by bench/qa32_calibrate.py.
SUPPORT_EDGE=0.9859941086135843

COUNT=re.compile(r'\b(\d+)\s+(?:more\s+|fewer\s+|less\s+)?([a-z]+)\b',re.I)
OWNER=re.compile(r"\b([A-Z][a-z]+)\s+(?:has|had|owns|holds|keeps|collected|bought|carries|possesses)\b")
LOSS=re.compile(r'\b(?:died|lost|spent|sold|ate|broke|removed|used|discarded|gave|vanished|fell|left over|withered|expired|destroyed)\b',re.I)
GROUP=re.compile(r'\b(?:each|every|per|among|between|groups?|divided|equally|shared|times|rate|ratio)\b',re.I)
REMAINDER=re.compile(r'\b(?:left|remain\w*|still|surviv\w*)\b',re.I)
FUNCTION=STOP|set('its their his her our these those some many there he she they over through after before although since however under among within while about other most also between another but both all one more this such two then'.split())


# ------------------------=
# FUNC: proposition
# DESC: Bind a claim to a stated premise by discourse role, independently of quotation order.
# ------------------=
def proposition(text):
    if (not isinstance(text,str) or len(text)>768 or not text.isascii() or
            UNSAFE.search(text) or BLOCK.search(text) or pair(text)):
        return
    if '"' not in text:
        named=re.fullmatch(r'(?:fact|evidence|statement|given):\s*([^?;:]+?)\s+(?:claim|conclusion|inference):\s*([^?;:]+?)\s+(?:is (?:this|it) supported|does (?:this|it) follow|is that guaranteed)\?',text.strip(),re.I)
        if named and max(map(len,named.groups()))<=280:
            return named.groups()
    parts=text.strip().split('"')
    if len(parts)!=5 or not all(0<len(x.strip())<=280 for x in parts[1::2]):
        return
    first,left,middle,right,end=parts
    frame=' '.join((first+' @ '+middle+' @ '+end).lower().split())
    frame=re.sub(r' +([,?.:])',r'\1',frame)
    if re.fullmatch(r'(?:is|was) @ (?:necessarily true|guaranteed|supported|justified|a logical consequence) (?:given|by|from|of|based on) @\?',frame):
        return right,left
    if re.fullmatch(r'(?:does|would|can) @ (?:guarantee|establish|prove|support|demonstrate|necessarily mean|show)(?: that)? @\?',frame):
        return left,right
    context=r'(?:if|given|assuming|from|suppose|based on|knowing|we know|consider|take as given)'
    inference=r'(?:(?:can|may|could) (?:we|i|you) (?:infer|deduce|conclude|establish)(?: that)?|does (?:this|that|it) (?:mean|prove|imply|show|establish|guarantee)(?: that)?)'
    if re.fullmatch(context+r' @[.,:]? (?:'+inference+r' @|must @ (?:be true|follow)|is @ (?:guaranteed|necessarily true|supported))\?',frame):
        return left,right


# ------------------------=
# FUNC: interpret_claim
# DESC: Reject reversed explicit arguments and distinguish lack of entailment from a factual denial.
# ------------------=
def interpret_claim(model,source,claim):
    a,b=tokens(source),tokens(claim)
    if not a or not b:
        return
    if (len(a)==len(b)==3 and a[0]!=a[2] and a==b[::-1] and
            a[1] in {'chase','pursue','follow','help','carry','push','serve','own','lead','watch'}):
        return Finding('no','unsupported_direction',())
    p=model.predict(source,claim)
    if p is not None and abs(p-.5)>=.15:
        return Finding('yes' if p>.5 else 'no','claim_support',(p,))


# ------------------------=
# FUNC: unit
# DESC: Normalize count nouns and common plural endings without collapsing different measures.
# ------------------=
def unit(word):
    w=word.lower()
    if w.endswith('ies') and len(w)>4:
        return w[:-3]+'y'
    if w.endswith(('ches','shes','xes','sses')):
        return w[:-2]
    return terms(w)[0]


# ------------------------=
# FUNC: bind_claims
# DESC: Record the subject and item of each explicit stock fact, preserving competing assertions.
# ------------------=
def bind_claims(story):
    claims=defaultdict(list)
    for sentence in re.split(r'[.!?;]\s*',story):
        owners=list(OWNER.finditer(sentence))
        for k,owner in enumerate(owners):
            end=owners[k+1].start() if k+1<len(owners) else len(sentence)
            clause=sentence[owner.end():end]
            for m in COUNT.finditer(clause):
                if re.match(r'\d+\s+(?:more|fewer|less)\b',m[0],re.I):
                    continue
                offset=len(re.findall(r'\b\d+\b',sentence[:owner.end()]))+len(re.findall(r'\b\d+\b',clause[:m.start()]))
                claims[owner[1],unit(m[2])].append(offset)
        yield dict(claims),len(re.findall(r'\b\d+\b',sentence))
        claims=defaultdict(list)


# ------------------------=
# FUNC: comparison
# DESC: Require the named subject to own both queried stock variables.
# ------------------=
def comparison(story,query):
    m=re.match(r'how many (more|fewer|less) (\w+) than (\w+) (?:does|did|has|had) (?:the )?(\w+)\b',query,re.I)
    if not m:
        return
    owner=m[4]
    names=[unit(m[2]),unit(m[3])]
    if names[0]==names[1]:
        return False
    bound=[[],[]]
    start=0
    # Ground an existential statement in its explicit location, never in an arbitrary named person.
    location=re.fullmatch(r'\s*(?:in|at|inside|on) (?:a |an |the )?(\w+),?\s+there (?:are|were) ([^.!?;]+)[.!?]?\s*',story,re.I)
    if location and location[1].lower()==owner.lower() and not OWNER.search(story):
        for j,mass in enumerate(re.finditer(r'\b\d+\s+([a-z]+)',location[2],re.I)):
            if unit(mass[1]) in names:
                bound[names.index(unit(mass[1]))].append(j)
    for claims,n in bind_claims(story):
        for i,name in enumerate(names):
            bound[i].extend(start+j for j in claims.get((owner,name),()))
        start+=n
    if any(len(xs)!=1 for xs in bound):
        return False
    a,b=bound[0][0],bound[1][0]
    return ('-',a,b,'owner_comparison') if m[1].lower()=='more' else ('-',b,a,'owner_comparison')


# ------------------------=
# FUNC: constraints
# DESC: Infer directed stock changes and rate denominators independently of the answer labels.
# ------------------=
def constraints(text,values):
    boundary=list(re.finditer(r'\bhow\s+(?:many|much|long|far|old)\b',text,re.I))
    if len(boundary)!=1:
        return False
    story,query=text[:boundary[0].start()],text[boundary[0].start():]
    binding=comparison(story,query)
    if binding is not None:
        return binding
    if len(values)!=2 or len(re.findall(r'\b\d+\b',story))!=2:
        return
    items=list(COUNT.finditer(story))
    rate=re.search(r'\b(?:per|each|every)\s+([a-z]+)\b',query,re.I)
    if rate and len(items)==2 and re.search(r'\b(?:total|in all|altogether|equally|same|evenly)\b',story,re.I):
        denominators=[k for k,m in enumerate(items) if unit(m[2])==unit(rate[1])]
        if len(denominators)==1 and not re.search(r'\d+\s+\w+\s+(?:per|each|every)\b',story,re.I):
            d=denominators[0]
            return '/',1-d,d,'unit_rate'
    if len(items)==2 and not GROUP.search(text):
        a,b=(unit(m[2]) for m in items)
        if a!=b and re.search(r'\b(?:altogether|combined|in total|in all)\b',query,re.I):
            if all(re.search(r'\b'+re.escape(m[2])+r'\b',query,re.I) for m in items):
                return '+',0,1,'joint_count'
        if a==b and re.search(r'\b(?:more|fewer|less)\b.+\bthan\b',query,re.I):
            names=OWNER.findall(story)
            if len(names)==2 and len(set(names))==2:
                first,second=query.lower().split(' than ',1) if ' than ' in query.lower() else ('','')
                for i,name in enumerate(names):
                    if name.lower() in terms(first) and names[1-i].lower() in terms(second):
                        return ('-',i,1-i,'owner_gap') if 'more' in terms(first) else ('-',1-i,i,'owner_gap')
    if len(items)!=2 or unit(items[0][2])!=unit(items[1][2]) or GROUP.search(text):
        return
    if any(unit(w)==unit(items[0][2]) for w in re.findall('[a-z]+',query,re.I)):
        if REMAINDER.search(query) and LOSS.search(story):
            if re.search(r'\b(?:added|earned|received|arrived|gained|more|fewer|bought|acquired)\b',story,re.I):
                return
            event=LOSS.search(story)
            if re.fullmatch(r'died|vanished|fell|withered|expired',event[0],re.I):
                loss=int(items[1].start()<event.start())
            else:
                loss=int(items[0].start()<event.start())
            stock=1-loss
            return '-',stock,loss,'stock_balance'


# ------------------------=
# FUNC: proof
# DESC: Reject inconsistent direction and inexact division rather than flipping the operands.
# ------------------=
def proof(values,relation):
    op,i,j,kind=relation
    if i==j or max(i,j)>=len(values):
        return
    a,b=values[i],values[j]
    if (op!='+' and a<b) or (op=='/' and a%b):
        return
    return (a-b if op=='-' else a+b if op=='+' else a//b),dict(operation='bound_quantity',rule=kind,
                                            steps=((op,i,j),),quantities=values)


# ------------------------=
# FUNC: harmless_case
# DESC: Restrict capitalization relaxation to grammatical words at actual sentence boundaries.
# ------------------=
def harmless_case(text):
    forms=defaultdict(set)
    for m in re.finditer(r'[A-Za-z][A-Za-z0-9_]*',text):
        word=m[0]
        key=word.lower()
        if key in FUNCTION and word.istitle() and (not m.start() or text[:m.start()].rstrip().endswith(('.',':','!','?',';'))):
            word=key
        forms[key].add(word)
    return all(len(s)==1 for s in forms.values())


# ------------------------=
# FUNC: grounded_span
# DESC: Admit only unique, disjoint spans whose ranked and local supporting evidence agree.
# ------------------=
def grounded_span(model,stem,options):
    parsed=frame(stem)
    if not parsed or UNSAFE.search(stem) or BLOCK.search(stem) or not harmless_case(stem):
        return
    body,q=parsed
    if len(options)!=2 or not (result:=model.solve(stem,options)):
        return
    selected,trace=result
    focus=set(terms(q))-STOP-FUNCTION
    support=[]
    for option in options:
        span=align(body,q,option.strip().rstrip('.'))
        if not span:
            return
        left,right=span[2]
        before=terms(re.split(r'[.!?;]\s+',body[:left])[-1])
        after=terms(re.split(r'[.!?;](?:\s|$)',body[right:])[0])
        context=before[::-1][:12]+after[:12]
        support.append(len(focus.intersection(context)))
    if support[selected]>=2 and support[selected]>support[1-selected]:
        return selected,dict(trace,operation='scoped_passage',support=support)


# ------------------------=
# FUNC: supported_clause
# DESC: License a positive clause by removing only intersective modifiers and trailing adjuncts.
# ------------------=
def supported_clause(source,claim):
    if not re.fullmatch(r"[a-zA-Z ,.'-]+",source+claim):
        return
    a,b=[re.findall(r"[a-z'-]+",text.lower()) for text in (source,claim)]
    if not a or not b or len(a)>72 or len(b)>72:
        return
    scope=set('not no nobody none never lacks neither nor without cannot may might possibly if unless seems appears looks pretend pretending fake imaginary former toy model picture photograph photo drawing painting statue claims says thinks instead only almost trying about wants plans would should could going'.split())
    if scope.intersection(a+b) or any("'" in w or '-' in w for w in a+b):
        return
    if a==b:
        return tuple(range(len(a)))
    if any(c in source.strip().rstrip('.') for c in ',.') or any(c in claim.strip().rstrip('.') for c in ',.'):
        return
    modifiers=set('small large big tall short young old little red orange yellow green blue purple white black brown gray grey pink striped wooden metal'.split())
    adjunct=set('in on near at by beside behind under over outside inside around through across along down up with while during'.split())
    indices=[]
    for i,w in enumerate(a):
        j=len(indices)
        if j==len(b):
            if w not in adjunct:
                return
            break
        if w==b[j] or w in ('a','an') and b[j] in ('a','an'):
            indices.append(i)
        elif w not in modifiers or i==0 or i+1==len(a) or a[i-1] in ('is','are','was','were'):
            return
    if len(indices)!=len(b) or len(b)<3:
        return
    # A progressive needs an explicit subject and a complete predicate.
    if any(w in ('is','are','was','were') and i>0 and i+1<len(b) and b[i+1].endswith('ing')
           for i,w in enumerate(b)):
        return tuple(indices)


class Verified(Quantitative):
    exploratory=False

    # ------------------------=
    # FUNC: infer
    # DESC: Resolve additional discourse requests only if no existing evidence has bound the response.
    # ------------------=
    def infer(self,stem,reason='unbound'):
        finding=super().infer(stem,reason)
        if not finding and reason=='unbound' and self.language and (claims:=proposition(stem)):
            prediction=interpret_claim(self.language,*claims)
            if self.exploratory:
                return prediction
            if prediction and prediction.value=='yes' and (aligned:=supported_clause(*claims)):
                return Finding('yes','supported_clause',aligned)
            if prediction and prediction.value=='yes' and prediction.support[0]>SUPPORT_EDGE:
                premise,claim=map(tokens,claims)
                shared=set(premise)&set(claim)
                if (len(shared)>=2 and not set('no not nobody never none without'.split()).intersection(premise+claim)
                        and all(w in premise for w in claim if w.isdigit())):
                    return Finding('yes','calibrated_support',prediction.support)
        return finding

    # ------------------------=
    # FUNC: calculation
    # DESC: Preserve older commitments and verify the experimental calculation before label binding.
    # ------------------=
    def calculation(self,text):
        if not text.isascii() or BLOCK.search(text) or not (values:=numbers(text)):
            return
        prior=self.evidence.compute(text,values)
        if prior:
            return prior
        rule=constraints(text,values)
        if rule is False:
            return
        if rule:
            return proof(values,rule)
        return self.quantities.calculate(text)

    # ------------------------=
    # FUNC: batch
    # DESC: Resolve only supported framing conflicts and preserve ambiguous entities.
    # ------------------=
    def batch(self,lines):
        values=super().batch(lines)
        for i,(line,t) in enumerate(zip(lines,self.traces,strict=True)):
            if values[i] or t['semantic']['reason']!='case_collision':
                continue
            stem,options=separate(line)
            decision=grounded_span(self.evidence,stem,options)
            if decision:
                idx,trace=decision
                values[i]=1.-2*idx
                t.update(final=values[i],changed=True,reading=trace)
                self.counts[trace['operation']]+=1
        return values


class Exploratory(Verified):
    """Reproduce the initial experimental claim head, including rejected guesses."""
    exploratory=True
