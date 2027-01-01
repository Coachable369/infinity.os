"""Local predicate proposal, signed role verification and bounded cross-clause inference."""
from dataclasses import dataclass
from pathlib import Path
import re,json,hashlib,math
from ali_vocab import variants
from ard import Edge,Scene,literal
from ard_structure import paths,ORDERED
from ard_reason import infer

NAME=r'[A-Z][a-zA-Z0-9_]{0,30}'
STOP=frozenset('is was were are be has had have been a the an to at of from than for in or it their its that'.split())
BLOCK=re.compile(r"\b(?:no|not|never|neither|nor|maybe|often|sometimes|unlikely|possibly|may|might|could|would|if|unless|without|except|instead|or|either|suppose|perhaps|deny|denies|allegedly|reportedly|pretends?|cannot|false|uncertain|notwithstanding)\b",re.I)
QUERY=re.compile(r'^(?:is there (?:sufficient )?evidence that|can we conclude that|is it (?:established|justified|known|supported) that|does the evidence show that) (.+)$',re.I)
PIN='333059a044a0b63b7d98bf415aa74e6f27b42aab7ed5f6871b7cb278aa9cc024'

# ------------------------=
# FUNC: terms
# DESC: Preserve relative direction, voice, polarity and word order with bounded morphology.
# ------------------=
def terms(span):
    ws=span.lower().split()
    if not 1<=len(ws)<=14 or any(not w.isalpha() or len(w)>31 for w in ws):
        return {}
    out={}
    for i,w in enumerate(ws):
        if w not in STOP:
            out['w:'+w]=1.
            for form in variants(w):
                out['s:'+form]=.85
            if len(w)>4:
                for j in range(len(w)-3):
                    out['c:'+w[j:j+4]]=.22
        if i:
            out['p:'+ws[i-1]+' '+w]=.8
    if ws[-1]=='by':
        for w in ws[:-1]:
            if w not in STOP:
                out['passive:'+w]=2.
    norm=math.sqrt(sum(x*x for x in out.values()))
    return {k:v/norm for k,v in out.items()}

class Verifier:
    # ------------------------=
    # FUNC: __init__
    # DESC: Accept a hash-checked, data-only calibrated router.
    # ------------------=
    def __init__(self,path=Path(__file__).with_name('amhr_binding.json'),pin=None):
        with path.open('rb') as f:
            raw=f.read(1000001)
        if len(raw)>1000000 or hashlib.sha256(raw).hexdigest()!=(pin or PIN):
            raise ValueError('unrecognized role weights')
        table=json.loads(raw)
        self.weights=table['weights']
        self.lexicon=table['lexicon']
        self.curve=table['curve']
        self.forms=table['forms']

    # ------------------------=
    # FUNC: rank
    # DESC: Generate competing readings before constructing an answer or inspecting alternatives.
    # ------------------=
    def rank(self,span,mode='learned'):
        if mode=='literal':
            return literal(span)
        if mode=='overlap':
            words=set(span.split())-STOP
            scores={}
            for form,kind in self.forms.items():
                tokens=set(form.split())-STOP
                scores[kind]=max(scores.get(kind,0.),len(tokens&words)/max(1,len(words|tokens)))
            return sorted(scores.items(),key=lambda x:-x[1])[:3]
        features=terms(span)
        if not any(k.startswith('s:') and k in self.weights for k in features):
            return []
        scores={k:0. for k in self.lexicon}
        for key,v in features.items():
            for name,w in self.weights.get(key,{}).items():
                scores[name]+=v*w
        m=max(scores.values())
        z=sum(math.exp(x-m) for x in scores.values())
        return [(k,math.exp(x-m)/z) for k,x in sorted(scores.items(),key=lambda x:-x[1])[:3]]

    # ------------------------=
    # FUNC: bind
    # DESC: Respect explicit verified meanings and never override a dispute with neural output.
    # ------------------=
    def bind(self,phrase,lang,mode):
        if not 1<=len(phrase.split())<=14:
            return
        memory=lang.lex.resolve(phrase)
        if memory:
            return (memory.concept,.99,'verified') if memory.verified and memory.concept in self.lexicon else None
        guesses=lang.binding.rank(phrase) if mode=='fixed' else self.rank(phrase,mode)
        if not guesses:
            return
        label,score=guesses[0]
        if label not in self.lexicon or label in ('unknown','association','like','property'):
            return
        if mode=='fixed':
            return label,score,'fixed'
        if len(guesses)>1 and score-guesses[1][1]<.13:
            return
        if mode in ('literal','overlap'):
            return (label,.9,mode) if score>=.32 else None
        fixed=lang.binding.rank(phrase)
        if fixed and fixed[0][0]!=label and fixed[0][1]>.8 and score<.85:
            return
        if score<.42:
            return
        return label,self.curve[min(9,int(score*10))],'learned'

# ------------------------=
# FUNC: clauses
# DESC: Expand scoped subjects and passive or inverted phrases without inventing referents.
# ------------------=
def clauses(text):
    prefix=re.fullmatch(r'(?:After|Before|During|Despite|Following|At|In|On) [a-z ]{1,54}, (.+)',text)
    if prefix:
        text=prefix[1]
    text=re.sub(r'^Only (?=[A-Z])','',text)
    relative=re.fullmatch(rf'({NAME}), (?:who|which) ([^,]+), (.+)',text)
    if relative:
        return [relative[1]+' '+relative[i] for i in (2,3)]
    relative=re.fullmatch(rf'(.+ ({NAME})), (?:who|which) (.+)',text)
    if relative:
        return [relative[1],relative[2]+' '+relative[3]]
    both=re.fullmatch(rf'({NAME}) and ({NAME}) (?:are|were) (?:both )?(.+)',text)
    if both:
        return [both[i]+' is '+both[3] for i in (1,2)]
    inv=re.fullmatch(rf'([A-Z][a-z ]+) ({NAME}) (?:is|was|lies|stood|sat|rests) ({NAME})',text)
    if inv:
        return [inv[3]+' '+inv[1].lower()+' '+inv[2]]
    shared=re.fullmatch(rf'({NAME}) (.+? {NAME}) and ([a-z].+ {NAME})',text)
    if shared:
        return [shared[1]+' '+shared[i] for i in (2,3)]
    return [text]

@dataclass(frozen=True)
class Claim:
    decision:bool
    support:tuple
    query:tuple
    score:float
    sources:tuple
    reversed:bool

# ------------------------=
# FUNC: prove
# DESC: Check query support against directed paths, including the opposite interpretation.
# ------------------=
def prove(stem,verifier,lang,mode='learned'):
    if len(stem)>1536 or not stem.isascii() or BLOCK.search(stem) or stem.count('?')!=1 or not stem.endswith('?'):
        return
    *facts,question=re.split(r'[.;]\s+',stem[:-1].strip())
    ask=QUERY.fullmatch(question)
    if not ask or not 1<=len(facts)<=8 or any(len(f)>320 for f in facts):
        return
    spans=[s for part in facts for s in clauses(part)]
    if len(spans)>12:
        return
    edges=[]
    sources=[]
    for sentence in [*spans,ask[1]]:
        item=re.fullmatch(rf'({NAME}) ([a-z ]{{1,144}}) ({NAME})(?: (?:through|despite|during|via|using|while) [a-z ]{{1,48}})?',sentence.strip())
        if not item or item[1]==item[3]:
            return
        reading=verifier.bind(item[2],lang,mode)
        if not reading:
            return
        kind,score,origin=reading
        a,b=item[1],item[3]
        if kind.startswith('-'):
            a,b=b,a
        edges.append(Edge(a,kind.lstrip('-'),b,score,origin))
        sources.append(origin)
    query=edges.pop()
    scene=Scene(edges=edges,query=query)
    extra=('faster',)
    links,_,_=paths(scene,extra_ordered=extra)
    if any(a==b and k in ORDERED|set(extra) for a,k,b in links):
        return
    key=query.source,query.kind,query.target
    inverse=query.target,query.kind,query.source
    if (key in links)==(inverse in links):
        return
    v=infer(scene,extra_ordered=extra)
    reverse=inverse in links
    if v.state=='conflict' or not reverse and v.value is not True:
        return
    proof=links[inverse if reverse else key]
    reliability=min([query.score]+[x.score for x in proof])
    if reliability<.72:
        return
    return Claim(not reverse,tuple((e.source,e.kind,e.target) for e in proof),key,reliability,tuple(sources),reverse)
