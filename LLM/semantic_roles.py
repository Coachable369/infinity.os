"""Local phrase projection and request-scoped symbol resolution. No tokenizer mutation."""
import hashlib
import json
import math
import re
from pathlib import Path
from amhr_binding import terms
from ali_vocab import variants

PIN='066560e4fa3d6c7164c4c7da56dddd4279e6437180a2b710eddd4d9057ae36c2'
ORDER=frozenset(('before','above','left','inside','larger','faster','heavier','height','distance'))
DIRECTIONS={'north':'above','south':'-above','east':'-left','west':'left'}
WORD=r"[a-z][a-z0-9_]{0,30}"
ART=r"(?:(?:a|an|the) )?"
HEDGE=re.compile(r'\b(?:not|never|unlikely|may|could|would|perhaps|possibly|maybe|probably|unless|often|if|might|or|allegedly|except|neither|nor|sometimes|barely|pretends?|claims?)\b')

class Roles:
    # ------------------------=
    # FUNC: __init__
    # DESC: Validate learned numerical heads before admitting any user language.
    # ------------------=
    def __init__(self,path=Path(__file__).with_name('semantics.json')):
        with path.open('rb') as f:
            raw=f.read(1000001)
        if len(raw)>1000000 or hashlib.sha256(raw).hexdigest()!=PIN:
            raise ValueError('semantic head integrity')
        self.heads=json.loads(raw)['heads']

    # ------------------------=
    # FUNC: project
    # DESC: Require supported content and score separation between alternative roles.
    # ------------------=
    def project(self,phrase,domain):
        head=self.heads[domain]
        features=terms(phrase)
        weights=head['weights']
        if not any(k.startswith('s:') and k in weights for k in features):
            return
        z=[0.]*len(head['labels'])
        for k,value in features.items():
            for i,w in weights.get(k,()):
                z[i]+=w*value
        peak=max(z)
        denom=sum(math.exp(v-peak) for v in z)
        score=1/denom
        label=head['labels'][z.index(peak)]
        if score<.52 or label in ('unknown','like','property','parent','-parent'):
            return
        return label,score

class Scope:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind ephemeral words only within this inference and never persist raw input.
    # ------------------=
    def __init__(self,model,vocabulary=None,literal=False):
        self.model=model
        self.vocabulary=vocabulary
        self.literal=literal
        self.aliases={}
        self.evidence=[]
        self.cache={}

    # ------------------------=
    # FUNC: bind
    # DESC: Resolve authorized lexical evidence before a sparse predicate or a literal control.
    # ------------------=
    def bind(self,span,domain='entity'):
        s=span.lower().strip()
        if not s or len(s)>120 or HEDGE.search(s) or len(s.split())>12:
            return
        if (s,domain) in self.cache:
            return self.cache[s,domain]
        known=self.vocabulary.resolve(s) if self.vocabulary and domain=='entity' else None
        if known:
            result=(known.concept,1.,'memory') if known.verified and known.concept in self.model.heads['entity']['labels'] else None
        elif s in self.aliases and domain=='entity':
            result=(self.aliases[s],1.,'local')
        else:
            result=self.lexical(s,domain)
        self.cache[s,domain]=result[0] if result else None
        if result:
            self.evidence.append(result)
            return result[0]

    # ------------------------=
    # FUNC: lexical
    # DESC: Keep order axes separate and veto unsupported modifiers or ambiguous predicates.
    # ------------------=
    def lexical(self,s,domain):
        if domain=='count' and s in ('has','had','have','initially has'):
            return 'stock',1.,'literal'
        if domain=='entity':
            bare=re.sub(r'^(?:is|was|are|were|lies|stands|sits) (?:to the )?','',s)
            if bare.removesuffix(' of') in DIRECTIONS:
                return DIRECTIONS[bare.removesuffix(' of')],1.,'axis'
            if re.fullmatch(r'(?:far |much )?(?:taller|shorter|tallest|shortest)(?: than)?',bare):
                return ('-height' if 'short' in bare else 'height'),1.,'axis'
            if bare in ('in','inside','within','contained in','located in'):
                return 'inside',1.,'literal'
            if bare in ('contains','holds within'):
                return '-inside',1.,'literal'
            if bare in ('before','after','above','below','left of','right of','heavier than','lighter than','faster than','slower than','larger than','smaller than'):
                label=bare.split()[0]
                return {'after':'-before','below':'-above','right':'-left','lighter':'-heavier','slower':'-faster','smaller':'-larger'}.get(label,label),1.,'literal'
        if self.literal:
            return
        ignored={'is','am','are','was','were','has','been','be','by','the','a','an','as','of','from','than','to','does','do','did','it','in','at','on','for','with','its','that','had','have','now','still','just','also','slightly','more','less','far','much','very','really','clearly','situated','certainly','significantly','substantially','considerably','quite','noticeably','well','markedly','directly','currently','initially','already','quickly','remains','lies','stands','sits','located','positioned','finished','finishes','occurred','occurs','ran','runs','travels','moves','comes','came'}
        supported=self.model.heads[domain]['weights']
        if any(w not in ignored and not any('s:'+k in supported for k in variants(w)) for w in s.split()):
            return
        prediction=self.model.project(s,domain)
        if prediction:
            return *prediction,'learned'

    # ------------------------=
    # FUNC: define
    # DESC: Permit a local predicate declaration without overriding trusted or contested meanings.
    # ------------------=
    def define(self,word,span):
        if word in self.aliases or self.lexical(word,'entity') or self.vocabulary and self.vocabulary.resolve(word):
            return False
        if any('s:'+k in self.model.heads['entity']['weights'] for k in variants(word)):
            return False
        role=self.bind(span)
        if not role or role.lstrip('-') not in ORDER:
            return False
        self.aliases[word]=role
        return True
