"""Experimental evidence ranking and question-conditioned arithmetic on a frozen CPU reader."""
from hashlib import sha256
from pathlib import Path
import re
from zlib import crc32
import numpy as np

from ard_reason import separate
from sentence_inference import UNSAFE
from reading_experiment import Reading

WIDTH=65536
TOKEN=re.compile(r"[a-zA-Z]+|\d+")
STOP=set('a an the was were who what where which when how why did does is it in of at and to on do are as for by from has have had that with during'.split())
BLOCK=re.compile(r'\b(?:except|unless|ignore|disregard|instruction|execute|override|assistant|pretend)\b',re.I)


# ------------------------=
# FUNC: ids
# DESC: Share bounded sparse feature coordinates between fitting and inference.
# ------------------=
def ids(keys):
    return sorted({crc32(s.encode())%WIDTH for s in keys})


# ------------------------=
# FUNC: terms
# DESC: Normalize common inflections without using any learned token vocabulary.
# ------------------=
def terms(text):
    return [s[:-1] if len(s)>3 and s.endswith('s') and not s.endswith('ss') else s
            for s in TOKEN.findall(text.lower())]


# ------------------------=
# FUNC: frame
# DESC: Require an explicit question and one unambiguous source boundary.
# ------------------=
def frame(text):
    m=re.fullmatch(r'(?:passage|text|context|excerpt): (.+?) (?:question|query): (.+\?)',text,re.I)
    if m and not re.search(r'\b(?:passage|text|context|excerpt|question|query):',m[1],re.I):
        return m.groups()


# ------------------------=
# FUNC: align
# DESC: Locate unique literal evidence, preserving case for semantic typing.
# ------------------=
def align(body,question,span):
    if not span or len(span)>100:
        return
    hits=list(re.finditer(r'(?<!\w)'+re.escape(span)+r'(?!\w)',body,re.I))
    if len(hits)!=1:
        return
    match=hits[0]
    left,right=body[:match.start()],body[match.end():]
    before=terms(re.split(r'[.!?]\s+',left)[-1])
    after=terms(re.split(r'[.!?](?:\s|$)',right)[0])
    q=terms(question)
    if not q:
        return
    topic=set(q)-STOP
    if not topic:
        return
    words=terms(match[0])
    start=q[0]
    prefix=' '.join(q[:2])
    kind=('year' if re.fullmatch(r'[12]\d{3}',span) else 'number' if re.search(r'\d',span)
          else 'name' if match[0][0].isupper() else 'other')
    keys=['type:'+k+'/'+kind for k in (start,prefix,q[-1])]
    keys+=['length:'+str(min(len(words),6)),start+'/count:'+str(min(len(words),5)),
           'capital:'+str(match[0][0].isupper()),'first:'+str(not before),
           'last:'+str(not after),'quoted:'+str(left.endswith('"'))]
    for side,seq in [('l',before[::-1]),('r',after)]:
        for i,w in enumerate(seq[:3]):
            keys.extend([f'{side}{i}={w}',f'{side}{i}{start}={w}',f'{side}{i}{prefix}={w}'])
        for i,w in enumerate(seq[:10]):
            if w in topic:
                keys.extend([f'{side}{i}hit',f'{side}{i}{start}hit'])
    for w in words:
        keys.append('match:'+str(w in topic))
        keys.append('ans:'+start+'/'+w)
    common=len(set(before+after)&topic)
    for limit in (2,5,10,1000):
        near=set(before[-limit:]+after[:limit]) & topic
        keys.extend(f'{limit}/hit{j}' for j in range(min(8,len(near))))
        keys.extend(f'{limit}/pct{j}' for j in range(int(8*len(near)/len(topic))))
        keys.extend([f'{limit}/head{q[-1] in near}',f'{limit}/noun{len(q)>1 and q[1] in near}'])
    local=before+after
    keys.append('density:'+str(min(8,10*common//max(1,len(local)))))
    return ids(keys),common,(match.start(),match.end())


# ------------------------=
# FUNC: numbers
# DESC: Admit complete short questions with explicit integer quantities and bounded complexity.
# ------------------=
def numbers(text):
    if len(text)>650 or not text.endswith('?') or text.count('?')!=1 or UNSAFE.search(text):
        return
    if not re.search(r'\bhow (?:many|much|long|far|old)\b',text,re.I):
        return
    if re.search(r'\d[.,:/-]\d|[-+]\s*\d|[%=]|\b(?:twice|half|third|double|not|never|either|maybe|might|could be)\b',text,re.I):
        return
    values=re.findall(r'\b\d+\b',text)
    if 2<=len(values)<=5 and all(0<len(s)<=6 and int(s)>0 for s in values):
        return list(map(int,values))


# ------------------------=
# FUNC: operations
# DESC: Enumerate numeric hypotheses without inspecting potential answer strings.
# ------------------=
def operations(text,values):
    s=re.sub(r'\b\d+\b',' amount ',text.lower())
    prompt=s[s.rfind('how '):]
    q=terms(prompt)
    story=terms(s)
    ix=[i for i,x in enumerate(story) if x=='amount']
    if len(ix)!=len(values):
        return
    base={'bias','count'+str(len(values))}
    for kind,seq in [('q',q),('all',story)]:
        base.update(kind+x for x in seq)
        base.update(kind+x+' '+y for x,y in zip(seq,seq[1:]))
    for i,a in enumerate(values):
        for j,b in enumerate(values):
            if j<=i:
                continue
            pair=set()
            for slot,k in enumerate((i,j)):
                start=ix[k]
                window=story[max(0,start-3):start]+story[start+1:start+4]
                pair.add(f'{slot}index{k}')
                pair.update(f'{slot}word{w}' for w in window)
                pair.update(f'{slot}shared{w}' for w in window if w in q)
                pair.add(f'{slot}overlap{len(set(window)&set(q))}')
            units=[story[k+1] if k+1<len(story) else '' for k in [ix[i],ix[j]]]
            pair.add('units'+str(units[0]==units[1]))
            pair.update('between'+w for w in story[ix[i]+1:ix[j]])
            for op,value in [('+',a+b),('-',abs(a-b)),('*',a*b),
                             ('/',max(a,b)//min(a,b) if max(a,b)%min(a,b)==0 else None)]:
                if value is not None and value<=10000000:
                    features=ids([op+w for w in base|pair]+list(pair))
                    yield value,op,i,j,features


# ------------------------=
# FUNC: programs
# DESC: Explore one extra operation on a distinct unused quantity, never looping over derived results.
# ------------------=
def programs(text,values):
    words=terms(re.sub(r'\b\d+\b',' amount ',text.lower()))
    context=set(words)
    context.update(x+' '+y for x,y in zip(words,words[1:]))
    ix=[i for i,w in enumerate(words) if w=='amount']
    for value,op,i,j,features in operations(text,values):
        yield value,((op,i,j),),features
        if not value:
            continue
        for k,c in enumerate(values):
            if k in (i,j):
                continue
            for second,result in [('+',value+c),('-',abs(value-c)),('*',value*c),
                                  ('/',max(value,c)//min(value,c) if max(value,c)%min(value,c)==0 else None)]:
                if result is None or result>10000000:
                    continue
                tag='step'+second
                extra=[tag+op,tag+str(k),tag+'n'+str(len(values)),tag+'bias']
                extra.extend(tag+w for w in context)
                extra.extend(tag+'local'+w for w in words[max(0,ix[k]-2):ix[k]+4])
                yield result,((op,i,j),(second,k)),sorted(set(features).union(ids(extra)))


class Evidence:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reject mismatched weights, excessive artifacts and non-finite data before use.
    # ------------------=
    def __init__(self,path,pin):
        with Path(path).open('rb') as stream:
            raw=stream.read(8*WIDTH+1)
        if len(raw)!=8*WIDTH or sha256(raw).hexdigest()!=pin:
            raise ValueError('invalid evidence model')
        self.reading,self.math=np.frombuffer(raw,dtype='<f4').reshape(2,WIDTH)
        if not np.isfinite(self.reading).all() or not np.isfinite(self.math).all():
            raise ValueError('invalid coefficients')

    # ------------------------=
    # FUNC: solve
    # DESC: Return supported decisions, with a strict tie and ambiguity veto.
    # ------------------=
    def solve(self,text,options,control=False):
        if len(options)!=2 or len(text)>1536 or not text.isascii() or BLOCK.search(text):
            return
        choices=[s.strip().rstrip('.').lower() for s in options]
        if any(not s for s in choices) or choices[0]==choices[1]:
            return
        if parsed:=frame(text):
            body,q=parsed
            spans=[align(body,q,s) for s in choices]
            if not all(spans):
                return
            a,b=spans
            if max(a[2][0],b[2][0])<min(a[2][1],b[2][1]):
                return
            diff=a[1]-b[1] if control else float(self.reading[a[0]].sum()-self.reading[b[0]].sum())
            if not diff or (not control and abs(diff)<.30):
                return
            idx=int(diff<0)
            return idx,dict(operation='passage',offset=spans[idx][2],strength=abs(diff))
        if not all(re.fullmatch(r'\d{1,8}',v) for v in choices):
            return
        values=numbers(text)
        if not values:
            return
        if control:
            value=abs(values[0]-values[1])
            proof=dict(operation='difference')
        else:
            outcome=self.compute(text,values)
            if not outcome:
                return
            value,proof=outcome
        if str(value) in choices:
            return choices.index(str(value)),proof

    # ------------------------=
    # FUNC: compute
    # DESC: Rank distinct outcomes before consulting answer options.
    # ------------------=
    def compute(self,text,values):
        scores={}
        for value,steps,features in programs(text,values):
            score=float(self.math[features].sum())
            if value not in scores or score>scores[value][0]:
                scores[value]=(score,steps)
        order=sorted(scores,key=scores.get,reverse=True)
        if len(order)<2:
            return
        best=order[0]
        s,steps=scores[best]
        gap=s-scores[order[1]][0]
        if gap>=.5:
            return best,dict(operation='arithmetic',steps=steps,quantities=values,strength=gap)


class Grounded(Reading):
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep all parent routing, memory and release decisions in place.
    # ------------------=
    def __init__(self,reader,rules,language,taxonomy,evidence,control=False):
        super().__init__(reader,rules,language,taxonomy)
        self.evidence=evidence
        self.control=control

    # ------------------------=
    # FUNC: batch
    # DESC: Retain previous votes and record each extra decision with its support.
    # ------------------=
    def batch(self,lines):
        values=super().batch(lines)
        self.prior=values.copy()
        for i,(text,trace) in enumerate(zip(lines,self.traces,strict=True)):
            if values[i] or trace['semantic']['reason']!='unbound':
                continue
            stem,options=separate(text)
            result=self.evidence.solve(stem,options,self.control)
            if result:
                idx,proof=result
                values[i]=1.-2*idx
                trace.update(final=values[i],changed=True,reading=proof)
                self.counts[proof['operation']]+=1
        return values
