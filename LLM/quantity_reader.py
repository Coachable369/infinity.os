"""Experimental question-only program ranking. No benchmark files or labels at runtime."""
from hashlib import sha256
from pathlib import Path
from math import log
import re
import numpy as np

from ard_reason import separate
from evidence_reader import BLOCK,Grounded,STOP,WIDTH,ids,numbers,programs,terms

LIMIT=log(2)


# ------------------------=
# FUNC: hypotheses
# DESC: Add operand binding and query alignment to the existing bounded arithmetic grammar.
# ------------------=
def hypotheses(text,values):
    # The frozen enumerator reserves "amount" for numeric positions.
    text=re.sub(r'\bamounts?\b','quantity',text,flags=re.I)
    words=terms(re.sub(r'\b\d+\b',' amount ',text))
    indices=[i for i,w in enumerate(words) if w=='amount']
    query=terms(text.lower().rsplit('how ',1)[-1])
    focus=set(query)-STOP-{'many','much','amount','more'}
    local=[]
    for i in indices:
        before=words[max(0,i-3):i]
        after=words[i+1:i+4]
        local.append((before,after,set(after)-STOP-{'amount'}))
    for v,steps,base in programs(text,values):
        op,i,j=steps[0]
        slots=[i,j]+[k for _,k in steps[1:]]
        sig=''.join(s[0] for s in steps)
        features=['expr/'+sig,'len/'+str(len(steps)),'coverage/'+str(len(values)-len(slots)),
                  op+'/common/'+str(bool(local[i][2]&local[j][2]))]
        for k,(before,after,context) in enumerate(local):
            role=str(slots.index(k)) if k in slots else 'skip'
            tag=op+role if role in ('0','1') else sig[-1]+role
            for prefix in [role,tag]:
                features.extend([prefix+'/aligned/'+str(bool(focus&context)),
                    prefix+'/unit/'+str(bool(after and after[0] in focus)),
                    prefix+'/other/'+str(any(bool(context&local[t][2]) for t in slots if t!=k))])
                features.extend(f'{prefix}:{p}:{word}' for p,word in enumerate(before+after,3-len(before)))
        yield v,steps,sorted(set(base).union(ids(features)))


class Quantities:
    # ------------------------=
    # FUNC: __init__
    # DESC: Validate size, digest and finite trained parameters before accepting the adapter.
    # ------------------=
    def __init__(self,path,pin):
        with Path(path).open('rb') as stream:
            raw=stream.read(4*WIDTH+1)
        if len(raw)!=4*WIDTH or sha256(raw).hexdigest()!=pin:
            raise ValueError('invalid quantity adapter')
        self.w=np.frombuffer(raw,dtype='<f4')
        if not np.isfinite(self.w).all() or np.max(abs(self.w))>100:
            raise ValueError('invalid coefficients')

    # ------------------------=
    # FUNC: calculate
    # DESC: Rank programs before inspecting options and reject unresolved competition.
    # ------------------=
    def calculate(self,text):
        if not text.isascii() or BLOCK.search(text) or not (values:=numbers(text)):
            return
        scores={}
        for v,steps,features in hypotheses(text,values):
            score=float(self.w[features].sum())
            if v not in scores or scores[v][0]<score:
                scores[v]=score,steps
        best=sorted(scores,key=lambda v:scores[v][0],reverse=True)
        if len(best)<2:
            return
        first,second=best[:2]
        top,steps=scores[first]
        gap=top-scores[second][0]
        if gap>=LIMIT:
            return first,dict(operation='quantities',steps=steps,quantities=values,strength=gap)


class Quantitative(Grounded):
    # ------------------------=
    # FUNC: __init__
    # DESC: Leave all existing reader layers and their evidence checks intact.
    # ------------------=
    def __init__(self,reader,rules,language,taxonomy,evidence,quantities):
        super().__init__(reader,rules,language,taxonomy,evidence)
        self.quantities=quantities

    # ------------------------=
    # FUNC: standalone
    # DESC: Honor the semantic reader's identity, conflict and prior binding checks without choices.
    # ------------------=
    def standalone(self,text):
        if not numbers(text):
            return
        result,_=self.parent.reader.interpret(text)
        if result is None:
            return self.calculation(text)

    # ------------------------=
    # FUNC: calculation
    # DESC: Commit to the same value even when a supplied pair omits the preferred answer.
    # ------------------=
    def calculation(self,text):
        if not text.isascii() or BLOCK.search(text) or not (values:=numbers(text)):
            return
        return self.evidence.compute(text,values) or self.quantities.calculate(text)

    # ------------------------=
    # FUNC: batch
    # DESC: Bind one calculation per identical question per call, only after earlier layers decline.
    # ------------------=
    def batch(self,lines):
        values=super().batch(lines)
        self.previous=values.copy()
        cache={}
        for i,(text,trace) in enumerate(zip(lines,self.traces,strict=True)):
            if values[i] or trace['semantic']['reason']!='unbound' or ' A) ' not in text:
                continue
            stem,options=separate(text)
            if len(set(options))!=2 or not all(re.fullmatch(r'\d{1,8}',s) for s in options):
                continue
            if stem not in cache:
                cache[stem]=self.calculation(stem)
            result=cache[stem]
            if result and str(result[0]) in options:
                values[i]=1.-2*options.index(str(result[0]))
                trace.update(final=values[i],changed=True,reading=result[1])
                self.counts['quantities']+=1
        return values
