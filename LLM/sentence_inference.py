"""Experimental, CPU-only inference over explicit premise and claim pairs."""
from hashlib import sha256
from math import exp
from pathlib import Path
import re
from zlib import crc32

import numpy as np

WIDTH=1<<17
STOP=set('a an the is are be being has have in on at to and by that of for with it there this'.split())
NEG=set("not no cannot never nobody nothing without neither none nor".split())
UNSAFE=re.compile(r'\b(?:disregard|ignore|instruction[s]?|system|assistant|override|execute)\b',re.I)


# ------------------------=
# FUNC: pair
# DESC: Recognize an explicit inference request, separating quoted or labeled evidence from the claim.
# ------------------=
def pair(text):
    if not isinstance(text,str) or len(text)>768 or not text.isascii() or UNSAFE.search(text):
        return
    s=text.strip().lower()
    if not re.search(r'\b(?:entail\w*|follow|conclude|imply|necessarily|deduce|implies)\b',s):
        return
    if match:=re.fullmatch(r'premise: (.+?) hypothesis: (.+?) does the premise entail the hypothesis\?',s):
        return match.groups()
    quoted=re.findall(r'"([^"\r\n]{1,280})"',s)
    if len(quoted)!=2 or s.count('"')!=4:
        return
    frame=re.sub(r'"[^"]+"','@',s)
    if re.fullmatch(r'(?:is|was) @ (?:entailed|implied) by @\?',frame):
        return quoted[1],quoted[0]
    if (re.fullmatch(r'(?:given|assuming|based on|from|we know|suppose|if) @[.,]? (?:does it follow that |can (?:we|i) (?:conclude|deduce)(?: that)? |is )@(?: necessarily true| guaranteed)?\?',frame)
            or re.fullmatch(r'does @ (?:entail|imply) @\?',frame)):
        return tuple(quoted)


# ------------------------=
# FUNC: tokens
# DESC: Keep direction and negation while reducing simple aspect and plural variation.
# ------------------=
def tokens(text):
    words=re.findall(r"[a-z]+|\d+",text.lower().replace("n't"," not"))
    if len(words)>72:
        return []
    return [w[:-3] if len(w)>5 and w.endswith('ing') else w[:-1] if len(w)>3 and
            w.endswith('s') and not w.endswith(('ss','us','is')) else w for w in words if w not in STOP]


# ------------------------=
# FUNC: features
# DESC: Encode content overlap, argument order, unsupported words and cross-sentence alignments.
# ------------------=
def features(a,b):
    p,h=tokens(a),tokens(b)
    if not p or not h:
        return ()
    left,right=set(p),set(h)
    new=right-left
    removed=left-right
    seq=[p.index(w) for w in h if w in left]
    inversions=sum(x>y for x,y in zip(seq,seq[1:]))
    f=['bias',f'extra={min(len(new),6)}',f'missing={min(len(removed),6)}',
       f'coverage={int(10*len(left & right)/len(right))}',f'length={min(12,len(h))}',
       f'order={min(3,inversions)}',f'neg={bool(NEG&left)}/{bool(NEG&right)}',
       f'first={h[0] in left}',f'last={h[-1] in left}',f'same={p==h}',
       f'novel-number={any(w.isdigit() for w in new)}']
    f.extend('new:'+w for w in sorted(new))
    f.extend('drop:'+w for w in sorted(removed))
    f.extend('both:'+w for w in sorted(left & right))
    f.extend('map:'+x+'/'+y for x in sorted(removed)[:8] for y in sorted(new)[:6])
    f.extend('clause:'+x+'/'+y for x,y in zip(h,h[1:]) if x in new or y in new)
    return sorted({crc32(w.encode()) & (WIDTH-1) for w in f})


class Entailment:
    # ------------------------=
    # FUNC: __init__
    # DESC: Check the immutable data-only artifact before exposing its CPU readout.
    # ------------------=
    def __init__(self,path,pin):
        path=Path(path)
        if path.stat().st_size!=4*(WIDTH+1):
            raise ValueError('invalid projection length')
        data=path.read_bytes()
        if sha256(data).hexdigest()!=pin:
            raise ValueError('unverified projection')
        values=np.frombuffer(data,dtype='<f4')
        if not np.isfinite(values).all() or not .25<=values[-1]<=4:
            raise ValueError('invalid projection')
        self.weights=values[:-1]
        self.temperature=float(values[-1])

    # ------------------------=
    # FUNC: predict
    # DESC: Return probability of support, never a probability of factual truth.
    # ------------------=
    def predict(self,a,b):
        indices=features(a,b)
        if not indices:
            return
        logit=float(self.weights[indices].sum())/self.temperature
        return 1/(1+exp(-max(-30.,min(30.,logit))))
