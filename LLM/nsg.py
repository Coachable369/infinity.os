"""Local semantic discourse layer. Session state belongs to one caller and is never persisted."""
from dataclasses import dataclass,field,replace
import hashlib,json
from pathlib import Path
from copy import deepcopy
import re
import torch
from nsg_model import tokens,restore,pack,CLASSES,TAGS
from ard import Scene,relation,quantities
from ard_memory import Experience
from ard_reason import infer,separate

RUN=Path(__file__).resolve().parent/'runs'
PRON={'she':1,'he':1,'her':1,'him':1,'it':2,'this':2,'they':0,'them':0}
FUNCTION=set('the an a does do did is was are were will could can would should have had has every each no any all only where when whether neither either which what before after while as on in under despite although if unless whenever but also now then first finally because and or so since later earlier unlike according actually correction instead rather there that by upon during one both for with to at from of here about not never yes'.split())
NUMBER='zero one two three four five six seven eight nine ten eleven twelve'.split()

# ------------------------=
# FUNC: models
# DESC: Authenticate both local CPU checkpoints before decoding caller content.
# ------------------=
def models():
    return (restore(RUN/'20270101T093900252029Z-53126/roles.bin','2219c76034cdd55009deb1e896e21bd5f07af7d3beeb5e1040fa3f62e4ce57b4'),
            restore(RUN/'20270101T093805814503Z-53046/encoder.bin','b96a2bfa7a98b688a532d197dc5171eb6fd2ec279cd72f03b857a4cb74982fe6'))

@dataclass
class Discourse:
    scene: Scene=field(default_factory=Scene)
    types: dict=field(default_factory=dict)
    nouns: dict=field(default_factory=dict)
    mentions: list=field(default_factory=list)
    refs: list=field(default_factory=list)
    unresolved: list=field(default_factory=list)
    cues: list=field(default_factory=list)
    owner: object=None
    revision: object=None
    turns: int=0

class Grounding:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind optional authorized DAM evidence and allow a non-neural control.
    # ------------------=
    def __init__(self,pair,store=None,control=None):
        self.role,self.pred=pair
        raw=(RUN/'20270101T094345749054Z-53370/vocabulary.json').read_bytes()
        if hashlib.sha256(raw).hexdigest()!='06a7c93b07db0414abde4a1af7f6a9d33478ad15fae77bdee8d27594341883bd':
            raise ValueError('Unknown development vocabulary')
        self.support=set(json.loads(raw))
        import secrets
        self.scope=secrets.token_hex(16)
        self.control=control
        self.rank=Experience(store,self.classify) if store else self.classify

    # ------------------------=
    # FUNC: classify
    # DESC: Score directed propositions independently of argument identities.
    # ------------------=
    def classify(self,span):
        if self.control:
            return self.control(span)
        words=tokens(span)
        forms=[words]
        if words and not words[0].endswith('s'):
            forms.append([words[0]+'s',*words[1:]])
        # Closed-set confidence is meaningless with no predicate support.
        if not any(w in self.support for f in forms for w in f):
            return []
        posterior=self.pred.relation(self.pred.project(pack(forms))).softmax(-1)
        # Back off to inflection only when the original is uncertain.
        p=posterior[0]
        if len(forms)>1 and float(p.max())<.55 and float(posterior[1].max())>.9:
            p=.3*p+.7*posterior[1]
        if float(p.max())<.4:
            return []
        p=p.tolist()
        return sorted(zip(CLASSES,p),key=lambda r:-r[1])[:3]

    # ------------------------=
    # FUNC: identify
    # DESC: Fuse learned mention and descriptor types with bounded, explicit referent candidates.
    # ------------------=
    def identify(self,ws,d,query):
        lower=[w.lower() for w in ws]
        if self.control:
            tag=[0]*len(ws)
            typ=tag
        else:
            z=self.role(pack([ws]))
            tag=self.role.tags(z)[0].argmax(-1).tolist()
            typ=self.role.reference(z)[0].argmax(-1).tolist()
        slots=[]
        for j,(s,w) in enumerate(zip(ws,lower)):
            prior=lower[j-1] if j else ''
            if w in PRON and not (w=='this' and j+1<len(ws) and tag[j+1]==1):
                options=[a for a in d.mentions if not PRON[w] or d.types.get(a)==PRON[w]]
                if not options and len(d.mentions)==1 and not d.types.get(d.mentions[0]):
                    options=d.mentions[:]
                if len(options)!=1:
                    d.unresolved.append([w,options])
                    return []
                a=options[0]
                d.refs.append((w,a))
            elif w in FUNCTION or not s[0].isalpha():
                continue
            elif prior=='the' and w in d.nouns:
                choices=d.nouns[w]
                if len(choices)!=1:
                    d.unresolved.append([w,choices])
                    return []
                a=choices[0]
                d.refs.append((w,a))
            elif (w in d.mentions or s[0].isupper() or
                  (tag[j]==1 and (j==0 or prior in ('the','each','every','no','a','an','any') or j==len(ws)-1))
                  or (self.control and prior=='the')):
                a=w
            else:
                continue
            slots.append((j,a))
        if not query:
            for _,a in slots:
                if a not in d.mentions:
                    d.mentions.append(a)
        if len(slots)==1 and not query:
            i,a=slots[0]
            if lower[i+1:i+2] in (['is'],['was'],['seems']):
                p=lower[-1]
                if 'not' in lower or 'never' in lower:
                    d.scene.facts[a+'_'+p]=False
                else:
                    d.scene.facts[a+'_'+p]=True
                    d.scene.properties.setdefault(a,[]).append(p)
                    if lower[i+2:i+3] in (['a'],['an'],['the']):
                        d.types[a]=typ[-1]
                        names=d.nouns.setdefault(p,[])
                        if a not in names:
                            names.append(a)
        d.cues.append([(w,TAGS[k]) for w,k in zip(ws,tag) if k])
        return slots

    # ------------------------=
    # FUNC: clause
    # DESC: Construct propositions after resolving role, modality and condition scope.
    # ------------------=
    def clause(self,s,d,query=False,guards=(),correct=False):
        ws=tokens(s)
        if not ws:
            return
        lower=[w.lower() for w in ws]
        sc=d.scene
        if any(w in lower for w in ('maybe','possibly','perhaps','might','could','allegedly','reportedly','may','would','suppose','imagine','either','except','or')) and not query:
            sc.gaps.append('Which alternative or hypothetical condition actually holds?')
            return
        parts=re.fullmatch(r'(?i)(?:if|unless|when)\s+(\w+) (?:is |was )?(not )?(\w+),\s*(.+)',s)
        if parts:
            a,no,p,rest=parts.groups()
            return self.clause(rest,d,query,guards+(((a+'_'+p).lower(),bool(no)==s.lower().startswith('unless')),),correct)
        if any(w in lower for w in ('if','unless')):
            sc.gaps.append('Separate the conditions and consequent.')
            return
        if len(ws)>128:
            raise ValueError('Split clauses longer than 128 tokens.')
        if any(w.isdigit() or w in NUMBER[2:] for w in lower):
            numeric=' '.join(str(NUMBER.index(w)) if w in NUMBER else w for w in lower)
            if quantities(numeric,sc,query):
                return
        slots=self.identify(ws,d,query)
        if len(slots)<2:
            if query or not slots:
                sc.gaps.append('Specify both entities and the relation.')
            return
        if query and len(slots)>2:
            sc.gaps.append('Ask about one pair at a time.')
            return
        prior=None
        for (i,a),(j,b) in zip(slots,slots[1:]):
            span=lower[i+1:j]
            negative=any(t in span for t in ('not','never','no')) or (i>0 and lower[i-1]=='no')
            if 'and' in span and prior:
                if span==['and']:
                    a,span=prior
                else:
                    a=prior[0]
            if 'which' in span or 'who' in span:
                span=span[max(k for k,t in enumerate(span) if t in ('which','who'))+1:]
            elif prior and span[:1]==[',']:
                a=prior[0]
            clean=[w for w in span if w not in ('is','are','was','were','did','does','do','the','not','never','a','an','and','also',',')]
            if not clean:
                continue
            prior=a,clean
            e=relation(a,' '.join(clean),b,self.rank,sc,guards,negative,query)
            if e is None:
                continue
            if query:
                sc.query=e
            else:
                if correct:
                    sc.edges[:]=[x for x in sc.edges if (x.kind,{x.source,x.target})!=(e.kind,{a,b})]
                sc.edges.append(e)

    # ------------------------=
    # FUNC: parse
    # DESC: Process complete sentences transactionally, retaining grounded state beyond native context.
    # ------------------=
    def parse(self,text,state=None):
        tokens(text)
        d=deepcopy(state) if state else Discourse()
        if d.owner not in (None,self.scope):
            raise ValueError('Foreign session')
        d.owner=self.scope
        if isinstance(self.rank,Experience):
            self.rank.index.check()
            if d.revision is not None and d.revision!=self.rank.index.rev:
                raise ValueError('Evidence revision changed. Restart the conversation.')
            d.revision=self.rank.index.rev
        d.turns+=1
        sc=d.scene
        sc.query=None
        d.cues=[]
        sc.gaps=[]
        with torch.inference_mode():
            for match in re.finditer(r'([^.!?;]+)([.!?;]|$)',separate(text)[0]):
                sent,mark=match.groups()
                sent=sent.strip()
                if not sent:
                    continue
                fix=bool(re.match(r'(?i)^(actually|correction|instead|rather)\b',sent))
                sent=re.sub(r'(?i)^(actually|correction|instead|rather)[:, ]+','',sent)
                for sub in re.split(r'\s*(?:,\s*)?\b(?:and|but|while|although|because)\s+(?=[A-Z]\w+\s+\w+)',sent):
                    self.clause(sub.strip(),d,mark=='?',correct=fix)
        if d.unresolved:
            sc.gaps.append('Clarify which entity is meant.')
        if d.turns>32 or len(d.mentions)>64 or len(sc.edges)+len(sc.samples)>96 or len(sc.spans)>128:
            raise ValueError('Start a new topic. The session exceeds the evidence budget.')
        return d
