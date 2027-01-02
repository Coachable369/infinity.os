"""Experimental CPU readout over an immutable Ariaes ORBR09 checkpoint."""
from bench.archive_paths import run_file
import hashlib
import re
import struct

import numpy as np

# ------------------------=
# FUNC: terms
# DESC: Extract exactly two alphabetic operands, keeping function words in operand positions.
# ------------------=
def terms(question):
    body,sep,options = question.lower().partition('?')
    if not sep:
        return None
    if options.strip().startswith('a) no b) yes'):
        sign = -1
    elif not options.strip() or options.strip().startswith('a) yes b) no'):
        sign = 1
    else:
        return None
    for pattern in (
        r'(?:are|do|could|would) ([a-z]+) and ([a-z]+) (?:be |have )?(?:close in meaning|similar (?:in meaning|meanings)|synonyms)',
        r'is ([a-z]+) (?:similar|close) in meaning to ([a-z]+)',
        r'does ([a-z]+) mean (?:roughly )?the same as ([a-z]+)',
    ):
        match = re.fullmatch(pattern,body.strip())
        if match:
            return (*match.groups(),sign)
    return None


class Lexicon:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the paired graph and quantized embedding planes. Build a compact CSR reverse index once.
    # ------------------=
    def __init__(self,path,expected):
        raw = path.read_bytes()
        if hashlib.sha256(raw).hexdigest()!=expected or raw[:8]!=b'ORBR09\0\0':
            raise ValueError('wrong lexical checkpoint')
        start = 16 + struct.unpack_from('<I',raw,12)[0]
        tag,_,n,poses,size = struct.unpack_from('<8s4I',raw,start)
        if tag!=b'ORBR08\0\0':
            raise ValueError('unsupported structure')
        offset = start+24+n*(poses*18+33)+poses*24
        count = struct.unpack_from('<I',raw,offset)[0]
        self.names = np.frombuffer(raw,'S24',count,offset+4)
        base = offset+4+24*count
        edges = np.frombuffer(raw,'<u8',(start+24+size-base)//8,base)
        a,b = (edges>>32).astype('i4'),edges.astype('i4')
        src,dst = np.concatenate((a,b)),np.concatenate((b,a))
        self.bounds = np.r_[0,np.bincount(src,minlength=count).cumsum()]
        self.edges = dst[np.argsort(src,kind='stable')]
        pos = raw.index(b'ORBL04\0\0',start+24+size)
        ns = struct.unpack_from('<I',raw,pos+8)[0]
        self.senses = np.frombuffer(raw,'<u8',ns,pos+20)
        pos += 20 + ns*8
        rows = struct.unpack_from('<I',raw,pos)[0]
        data = np.frombuffer(raw,[('word','S24'),('vector','i1',296)],rows,len(raw)-320*rows)
        self.words = data['word'].copy()
        self.vectors = data['vector']
        if not np.all(self.words[:-1]<self.words[1:]):
            raise ValueError('invalid word table')

    # ------------------------=
    # FUNC: lookup
    # DESC: Require exact tokens even at the edge of the sorted index.
    # ------------------=
    @staticmethod
    def lookup(table,word):
        if not (word.isascii() and word.isalpha() and len(word)<=24):
            return None
        token = word.lower().encode()
        i = int(table.searchsorted(token))
        return i if i<len(table) and table[i]==token else None

    # ------------------------=
    # FUNC: features
    # DESC: Compute symmetric evidence without benchmark metadata or term identities in the readout.
    # ------------------=
    def features(self,a,b):
        i,j = self.lookup(self.names,a),self.lookup(self.names,b)
        direct = shared = cosine = overlap = 0.
        if i is not None and j is not None:
            x,y = self.edges[self.bounds[i]:self.bounds[i+1]],self.edges[self.bounds[j]:self.bounds[j+1]]
            direct = float(j in x)
            shared = len(np.intersect1d(x,y,assume_unique=True))
            cosine = shared / max(1,(len(x)*len(y))**.5)
            overlap = shared / max(1,min(len(x),len(y)))
        i,j = self.lookup(self.words,a),self.lookup(self.words,b)
        local = context = positive = negative = 0.
        if i is not None and j is not None:
            x,y = self.vectors[[i,j]].astype('i4')
            local = (x[:96] @ y[:96])/16129
            context = (x[96:] @ y[96:])/16129
            key = (min(i,j)<<33)|(max(i,j)<<1)
            k = self.senses.searchsorted(np.uint64(key))
            if k<len(self.senses):
                value = int(self.senses[k])
                positive,negative = float(value==key+1),float(value==key)
        return np.array([context,local,positive,negative,direct,np.log1p(shared),cosine,overlap])

# ------------------------=
# FUNC: train
# DESC: Optimize balanced binary cross entropy with a unit ridge penalty and an unpenalized intercept.
# ------------------=
def train(x,y):
    if not np.isfinite(x).all() or set(y)!={0,1}:
        raise ValueError('invalid training observations')
    scale = x.std(axis=0).clip(.01)
    center = x.mean(axis=0)
    z = np.column_stack((np.ones(len(y)),(x-center)/scale))
    weights = len(y)/(2*np.bincount(y)[y])
    penalty = np.eye(z.shape[1])
    penalty[0,0] = 0
    w = np.zeros(z.shape[1])
    for _ in range(40):
        p = 1/(1+np.exp(-(z@w).clip(-40,40)))
        g = z.T@(weights*(p-y))+penalty@w
        h = (z.T*(weights*p*(1-p)))@z+penalty
        if np.max(np.abs(g))<1e-8:
            break
        w -= np.linalg.solve(h,g)
    else:
        raise ValueError('optimizer failed to converge')
    w[1:] /= scale
    w[0] -= center@w[1:]
    return w

# ------------------------=
# FUNC: predict
# DESC: Return signed first-choice margins with explicit abstention outside the supported relation.
# ------------------=
def predict(lex,weights,prompt):
    parsed = terms(prompt)
    if not parsed:
        return None
    a,b,sign = parsed
    x = lex.features(a,b)
    if not np.any(x):
        return None
    return float(sign*(weights[0]+x@weights[1:]))

STOP = frozenset('a an the is was were be it he she they his her their to of with as at from by and or for in on into out that this had has have did do been my i me him them its'.split())

# ------------------------=
# FUNC: content
# DESC: Map English phrases to normalized resident vectors, with conservative suffix fallback.
# ------------------=
def content(lex,text):
    ids = []
    for token in re.findall('[a-z]+',text.lower()):
        if token in STOP:
            continue
        variants = [token]
        for suffix in ('ed','ing','s'):
            if token.endswith(suffix):
                variants += [token[:-len(suffix)],token[:-len(suffix)]+'e']
        for word in variants:
            i = lex.lookup(lex.words,word)
            if i is not None:
                ids.append(i)
                break
    return ids

# ------------------------=
# FUNC: alignment
# DESC: Measure bidirectional token support and sentence alignment in both frozen semantic spaces.
# ------------------=
def alignment(lex,left,right):
    if not left or not right:
        return np.zeros(12)
    out = []
    for part in (slice(0,96),slice(96,None)):
        x,y = (lex.vectors[ids,part].astype(float)/127 for ids in (left,right))
        cross = x@y.T
        a,b = x.sum(0),y.sum(0)
        out.extend([float(a@b)/max(.001,np.linalg.norm(a)*np.linalg.norm(b)),cross.mean(),
                    cross.max(),cross.max(0).mean(),cross.max(1).mean(),cross.min()])
    return np.array(out)

# ------------------------=
# FUNC: causal_features
# DESC: Subtract alternative evidence so swapping the options exactly negates the decision.
# ------------------=
def causal_features(lex,prompt):
    match = re.fullmatch(r'(.+) Which is the more likely (cause|effect|solution)\? A\) (.+) B\) (.+) Answer A or B\.',prompt)
    if not match:
        return None
    premise,task,a,b = match.groups()
    base = content(lex,premise)
    diff = alignment(lex,base,content(lex,a))-alignment(lex,base,content(lex,b))
    return np.r_[diff,diff if task=='cause' else -diff]

# ------------------------=
# FUNC: main
# DESC: Explicit opt-in CPU semantic comparison, never a silent replacement for promoted chat.
# ------------------=
def main():
    import argparse
    import json
    from versions import ROOT,paths,read
    cli = argparse.ArgumentParser(description='Compare two English words with the experimental Ariaes semantic head.')
    cli.add_argument('first')
    cli.add_argument('second')
    args = cli.parse_args()
    path = ROOT/'bench/results/candidate12/head.json'
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest()!='ec3f07c04eec829383560156e0e005997ab0c01879e70c8bf80dbf2b7bea7a11':
        raise ValueError('unverified readout')
    head = json.loads(data)
    entry = read()['versions']['0.11.0']
    lex = Lexicon(run_file(paths(entry)[1]),head['model'])
    margin = predict(lex,head['weights'],f'Are {args.first} and {args.second} similar in meaning?')
    if margin is None or margin==0:
        cli.error('No reliable comparison available for these words.')
    print(json.dumps(dict(parent='0.11.0',experimental=True,similar=bool(margin>0),margin=margin)))

if __name__=='__main__':
    main()
