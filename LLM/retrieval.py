"""Local document search, bounded features and prompt construction for a CPU Ariaes reranker."""
from collections import Counter,defaultdict
from functools import lru_cache
import hashlib
import math
from pathlib import Path
import re
import struct

ROOT = Path(__file__).resolve().parent
LEX = (ROOT/'artifacts/relations/words.bin').read_bytes()
if hashlib.sha256(LEX).hexdigest()!='02c602badd46ecded152311133a1d390eab890f8b186bffab591e64ae4ebd68d':
    raise ValueError('unknown lexicon')
SIZE = int.from_bytes(LEX[:4],'little')
STOP = set('a an the and or if it is was were are be being been have has had can could should do does did from in into for to of by at on as with that this these those my me you i we us your its their his her what which how who whose where when why about please tell give find explain'.split())
TEMPLATES = ('question {q} text {p} match {m} answer',
             'does {p} answer {q} with {m} A yes B no',
             'question {q} information {m} document {p} is this related')
# ------------------------=
# FUNC: entry
# DESC: Read one immutable WordNet record from the bundled compact index.
# ------------------=
def entry(i):
    at = 4+4*SIZE+struct.unpack_from('<I',LEX,4+4*i)[0]
    end = LEX.index(b'\0',at)
    return LEX[at:end],end+1

# ------------------------=
# FUNC: senses
# DESC: Build a sparse concept vector keyed by direct synonym IDs, for use within the local library.
# ------------------=
def senses(term):
    if not term.isascii() or not term.isalpha() or len(term)<3:
        return ()
    raw = term.encode()
    lo,hi = 0,SIZE
    while lo<hi:
        mid = (lo+hi)//2
        word,at = entry(mid)
        if word==raw:
            count = min(10,int.from_bytes(LEX[at:at+2],'little'))
            return (mid,*(int.from_bytes(LEX[j:j+3],'little') for j in range(at+2,at+2+3*count,3)))
        if word<raw:
            lo = mid+1
        else:
            hi = mid
    return ()

# ------------------------=
# FUNC: tokens
# DESC: Split text into ordinary terms without interpreting markup, paths or instructions.
# ------------------=
def tokens(text):
    return re.findall(r'[^\W_]+',text.casefold())[:256]

# ------------------------=
# FUNC: terms
# DESC: Fold regular plurals and remove function words before lexical matching.
# ------------------=
def terms(row):
    return [w[:-1] if len(w)>4 and w.endswith('s') and not w.endswith(('ss','us','is')) else w
            for w in row if w not in STOP and len(w)<=64]

# ------------------------=
# FUNC: vector
# DESC: Accumulate a normalized sparse synonym embedding separately from exact lexical matches.
# ------------------=
def vector(row,lookup):
    v = Counter()
    for term in set(row):
        ids = lookup(term)
        for i in ids:
            v[i] += 1/math.sqrt(len(ids))
    norm = math.sqrt(sum(a*a for a in v.values())) or 1
    return {k:x/norm for k,x in v.items()}

class Index:
    # ------------------------=
    # FUNC: __init__
    # DESC: Own a finite per-library inverted index. Index one article sentence or user passage per row.
    # ------------------=
    def __init__(self,passages):
        if not 0<len(passages)<=8192 or any(not s.strip() or len(s)>4096 for s in passages):
            raise ValueError('expected 1 to 8192 nonempty passages up to 4096 characters')
        self.passages = tuple(passages)
        self.rows = [tokens(s) for s in passages]
        self.words = [terms(r) for r in self.rows]
        self.lookup = lru_cache(maxsize=8192)(senses)
        self.lex = defaultdict(list)
        self.sem = defaultdict(list)
        self.mean = sum(map(len,self.words))/len(passages) or 1
        for i,row in enumerate(self.words):
            for w,n in Counter(row).items():
                self.lex[w].append((i,n))
            for k,x in vector(row,self.lookup).items():
                self.sem[k].append((i,x))

    # ------------------------=
    # FUNC: search
    # DESC: Collect BM25, concept cosine, coverage and order evidence for independent candidates.
    # ------------------=
    def search(self,question):
        if not 0<len(question)<=1024:
            raise ValueError('invalid question length')
        query = tokens(question)
        keys = list(dict.fromkeys(terms(query)))
        n = len(self.words)
        scores = [[0.,0.,0.,0.] for _ in self.words]
        for k in keys:
            hits = self.lex.get(k,())
            idf = math.log1p((n-len(hits)+.5)/(len(hits)+.5))
            for i,f in hits:
                scores[i][0] += idf*f*2.2/(f+1.2*(.25+.75*len(self.words[i])/self.mean))
                scores[i][2] += 1/len(keys)
        for k,x in vector(keys,self.lookup).items():
            for i,y in self.sem.get(k,()):
                scores[i][1] += x*y
        bigrams = set(zip(keys,keys[1:]))
        for i,row in enumerate(self.words):
            if bigrams and scores[i][2]:
                scores[i][3] = len(bigrams.intersection(zip(row,row[1:])))/len(bigrams)
        return scores

# ------------------------=
# FUNC: prompt
# DESC: Fit role, evidence and coverage into the existing fixed vocabulary, using bounded local aliases.
# ------------------=
def prompt(q,row,score,ids,template):
    shared = set(terms(q))&set(terms(row))
    aliases = {}
    # ------------------------=
    # FUNC: compact
    # DESC: Use local symbols for unknown words and preserve query-document co-reference.
    # ------------------=
    def compact(seq):
        out = []
        for w in seq:
            if w in ids:
                out.append(w)
            elif w.isdigit():
                out.append('number')
            else:
                out.append(aliases.setdefault(w,chr(97+len(aliases)%26)))
        return ' '.join(out)
    qtext = compact(q[:14])
    content = compact(row[:28])
    meta = f'{round(score[2]*9)} {round(score[1]*9)} {round(score[3]*9)} {min(9,len(shared))}'
    return TEMPLATES[template].format(q=qtext,p=content,m=meta)

# ------------------------=
# FUNC: vocabulary
# DESC: Read a verified native vocabulary without importing development ML libraries.
# ------------------=
def vocabulary(path,expected):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest()!=expected:
        raise ValueError('ranker digest')
    n = struct.unpack_from('<I',data,8)[0]
    at = 32
    ids = {}
    for i in range(n):
        size = data[at]
        ids[data[at+1:at+1+size].decode('ascii')] = i
        at += size+1
    return ids

class Worker:
    # ------------------------=
    # FUNC: __init__
    # DESC: Own an isolated native worker for a single local client.
    # ------------------=
    def __init__(self,path,expected,reuse=True):
        import subprocess
        self.ids = vocabulary(path,expected)
        cmd = [ROOT.parent/'build/cargo/release/rank',path,expected,'reuse' if reuse else 'cold']
        self.child = subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE)

    # ------------------------=
    # FUNC: score
    # DESC: Accept only compact token rows and require a complete finite response frame.
    # ------------------=
    def score(self,lines,bounds=None):
        if not 1<=len(lines)<=256 or any(not re.fullmatch(r'[a-zA-Z0-9 ]{1,512}',s) for s in lines):
            raise ValueError('invalid worker input')
        header = ''
        if bounds is not None:
            if len(bounds)!=len(lines)+2 or any(not math.isfinite(v) for v in bounds):
                raise ValueError('invalid bounds')
            header = '@'+','.join(map(str,bounds))+'\t'
        self.child.stdin.write((header+'\t'.join(lines)+'\n').encode())
        self.child.stdin.flush()
        ns,skipped = struct.unpack('<QQ',self.child.stdout.read(16))
        count = len(lines) if not header else struct.unpack('<Q',self.child.stdout.read(8))[0]
        if not 1<=count<=len(lines):
            raise ValueError('invalid response count')
        scores = list(struct.unpack('<'+str(count)+'f',self.child.stdout.read(4*count)))
        if not all(map(math.isfinite,scores)):
            raise ValueError('nonfinite score')
        return scores,ns,skipped

    # ------------------------=
    # FUNC: close
    # DESC: Close pipes and wait for the request-local worker.
    # ------------------=
    def close(self):
        self.child.stdin.close()
        self.child.stdout.close()
        if self.child.wait()!=0:
            raise RuntimeError('rank worker failed')

# ------------------------=
# FUNC: combine
# DESC: Scale lexical strength within the candidate pool and add separately calibrated semantic and neural signals.
# ------------------=
def combine(features,logits,policy):
    sem,match,neural = policy
    peak = max((row[0] for row in features),default=0.) or 1.
    return [bm/peak + sem*cos + match*(coverage+bigram) + neural*math.tanh(v/2)
            for (bm,cos,coverage,bigram),v in zip(features,logits,strict=True)]

# ------------------------=
# FUNC: best_evidence
# DESC: Prune only candidates that cannot win or come within the requested ambiguity margin.
# ------------------=
def best_evidence(index,question,worker,selection,margin=0.,eligible=None,prune=True):
    policy = selection['policy']
    features = index.search(question)
    base = combine(features,[0.]*len(features),policy)
    order = sorted(range(len(base)) if eligible is None else eligible,key=lambda i:(-base[i],i))
    best,second,winner,calls,skipped = -math.inf,-math.inf,None,0,0
    q = tokens(question)
    # tanh is bounded. Even the largest possible neural contribution cannot beat this upper bound.
    bound = abs(policy[2])
    while calls<len(order):
        if prune and base[order[calls]]+bound < best-margin:
            break
        end = min(len(order),calls+256)
        batch = order[calls:end]
        inputs = [prompt(q,index.rows[i],features[i],worker.ids,selection['template']) for i in batch]
        bounds = [policy[2],margin,*(base[i] for i in batch)] if prune else None
        logits,_,saved = worker.score(inputs,bounds)
        skipped += saved
        for i,v in zip(batch[:len(logits)],logits,strict=True):
            score = base[i]+policy[2]*math.tanh(v/2)
            if score>best or (score==best and i<winner):
                second,best,winner = best,score,i
            else:
                second = max(second,score)
        calls += len(logits)
        if calls<end:
            break
    return winner,second>=best-margin,calls,skipped

# ------------------------=
# FUNC: document_scores
# DESC: Reward rare-term coverage and local co-occurrence within one contiguous 32-token span.
# ------------------=
def document_scores(index,q,features,coverage,local):
    keys = set(terms(tokens(q)))
    n = len(index.words)
    weights = {k:math.log1p((n+.5)/(len(index.lex[k])+.5)) for k in sorted(keys)}
    total = sum(weights.values()) or 1.
    scores = [f[0] for f in features]
    for i,base in enumerate(scores):
        if not base:
            continue
        row = index.words[i]
        seen = {}
        active = peak = 0.
        for pos,w in enumerate(row):
            if pos>=32 and seen.get(row[pos-32])==pos-32:
                active -= weights[row[pos-32]]
            if w in weights:
                if seen.get(w,-33)<=pos-32:
                    active += weights[w]
                seen[w] = pos
                peak = max(peak,active)
        covered = sum(weights[w] for w in seen)
        scores[i] *= 1 + (coverage*covered+local*peak)/total
    return scores
