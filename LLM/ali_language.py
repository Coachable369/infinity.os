"""Experimental grounding at the existing NSG to ARD boundary."""
from ali_binding import ROOT,read_model
from ali_vocab import Vocabulary,nouns
from nsg import Grounding,PRON,FUNCTION,tokens,re
from ard import relation
from ard_reason import infer
from dataclasses import replace

RUN=ROOT/'runs/20270101T101120162424Z-55884'
PINS={723:'943f4646206baaa1dbb9a204751d00539378ff3b3c4c304b120679aa568a0b77',
      791:'c4897cc4641649d2f3010adfb7c2347b14d7ea96a0c446a1c6ce5cf2d8d137bf',
      913:'179d6d7d083802d029b039508504c1bab2035ac4fea1877b1b69aa7d662b8bf8'}

class Language(Grounding):
    ordered=('faster',)

    # ------------------------=
    # FUNC: __init__
    # DESC: Reuse the original NSG entity encoder and immutable DAM journal view.
    # ------------------=
    def __init__(self,pair,store=None,*,domain='language',seed=723,binding=True,vocabulary=True,control=None):
        super().__init__(pair,store,control)
        self.binding=read_model(RUN/f'all-{seed}.json',PINS[seed]) if binding and not control else None
        self.lex=Vocabulary(store if vocabulary else None,domain)
        self.vocabulary=vocabulary
        self.evidence=[]

    # ------------------------=
    # FUNC: classify
    # DESC: Prefer verified domain bindings, refuse contested senses, otherwise use supervised directed evidence.
    # ------------------=
    def classify(self,span):
        memory=self.lex.resolve(span)
        if memory is not None:
            self.evidence.append(memory)
            if memory.verified and memory.concept in self.allowed:
                return [(memory.concept,.9)]
            return []
        if self.binding:
            return self.binding.rank(span)
        return super().classify(span)

    @property
    # ------------------------=
    # FUNC: allowed
    # DESC: Restrict learned phrases to the finite set of typed predicates.
    # ------------------=
    def allowed(self):
        from nsg_model import CLASSES
        return set(CLASSES)|{'faster','-faster'}

    # ------------------------=
    # FUNC: parse
    # DESC: Isolate trace data by request.
    # ------------------=
    def parse(self,text,state=None):
        self.evidence=[]
        return super().parse(text,state)

    # ------------------------=
    # FUNC: verdict
    # DESC: Validate the learned order dimension independently of other orderings.
    # ------------------=
    def verdict(self,text):
        return infer(self.parse(text).scene,extra_ordered=self.ordered)

    # ------------------------=
    # FUNC: identify
    # DESC: Keep typed discourse candidates and constrain noisy common-noun predictions in named spans.
    # ------------------=
    def identify(self,ws,d,query):
        if not self.vocabulary:
            return super().identify(ws,d,query)
        names=[(j,w.lower()) for j,w in enumerate(ws) if w[0].isupper() and w.lower() not in FUNCTION|set(PRON)|{'though','who','only','then','when'}]
        known={w for _,w in names}
        normalized=ws[:]
        for j,w in enumerate(ws):
            if w[0].isupper() and w.lower() not in known and w.lower() not in PRON:
                normalized[j]=w.lower()
        slots=super().identify(normalized,d,query)
        if len(names)>=2:
            slots=[(j,w) for j,w in slots if w in known or ws[j].lower() in PRON]
        return slots

    # ------------------------=
    # FUNC: clause
    # DESC: Ground type declarations, scoped modifiers, coordination and corrections before span binding.
    # ------------------=
    def clause(self,s,d,query=False,guards=(),correct=False):
        s=s.strip()
        sc=d.scene
        if query:
            s=re.sub(r'(?i)^(?:is (?:there (?:sufficient )?evidence|it (?:true|established|justified|known)) that|can we conclude that)\s+','',s)
        decl=re.fullmatch(r'([A-Z]\w*) (?:is|was) (?:an?|the) ([a-z]+)',s)
        if decl and not query and not guards:
            name,noun=decl[1].lower(),decl[2]
            if correct:
                for refs in d.nouns.values():
                    if name in refs:
                        refs.remove(name)
                d.types.pop(name,None)
            super().clause(s,d,False,guards,correct)
            if self.vocabulary:
                event=self.lex.resolve(noun)
                typ=({'person':1,'object':2}.get(event.concept,0) if event else nouns().get(noun))
                if typ is not None:
                    d.types[name]=typ
            if name not in d.mentions:
                d.mentions.append(name)
            refs=d.nouns.setdefault(noun,[])
            if name not in refs:
                refs.append(name)
            return
        # Quantification over a shared predicate distributes to each listed subject.
        coord=re.fullmatch(r'([A-Z]\w*) and ([A-Z]\w*) (?:are|were) (?:both )?(.+)',s)
        if coord and not query:
            for subject in coord.group(1,2):
                super().clause(subject+' is '+coord[3],d,False,guards,correct)
            return
        relative=re.fullmatch(r'([A-Z]\w*),\s*(?:(?:who|which)\s+)?([^,]+),\s*(.+)',s)
        if relative and not query and not guards:
            for sub in relative.group(2,3):
                super().clause(relative[1]+' '+sub,d,False,guards,correct)
            return
        if not query and re.match(r'(?i)^(?:though|although|while)\s+',s) and ',' in s:
            left,right=s.split(',',1)
            super().clause(left.split(None,1)[1],d,False,guards,correct)
            s=right.strip()
        if not query and not guards and re.search(r'\b(may|might|possibly|perhaps|could|would|suppose|if|unless|when|either|except|or)\b',s.lower()):
            return super().clause(s,d,query,guards,correct)
        # Separate adjuncts only when they do not name a participant or add a condition.
        if ',' in s:
            left,right=s.split(',',1)
            if re.fullmatch(r'(?:After|Before|During|Despite|Following|At|In|On|Returning to) [a-z ]+',left):
                s=right.strip()
        pron=re.match(r'(?i)^(he|she|it|they)\b',s)
        if pron and not query and self.vocabulary:
            w=pron[1].lower()
            possible=[name for name in d.mentions if not d.types.get(name) or not PRON[w] or d.types[name]==PRON[w]]
            if len(possible)!=1:
                d.unresolved.append((w,possible))
                sc.gaps.append('Who does '+w+' refer to?'+(' Choose from '+', '.join(possible)+'.' if possible else ''))
                return
        super().clause(s,d,query,guards,correct)

class Session:
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep at most eight explicitly named topics inside one user-bound reader.
    # ------------------=
    def __init__(self,reader):
        self.reader=reader
        self.active='default'
        self.topics={}

    # ------------------------=
    # FUNC: select
    # DESC: Do not evict the previous topic or silently reuse a different profile.
    # ------------------=
    def select(self,name):
        if not re.fullmatch('[a-z][a-z0-9_]{0,31}',name):
            raise ValueError('invalid topic')
        if name not in self.topics and len(self.topics)>=8:
            raise OverflowError('topic budget')
        self.active=name

    # ------------------------=
    # FUNC: turn
    # DESC: Only persist unambiguous state inside this temporary conversation.
    # ------------------=
    def turn(self,text):
        state=self.topics.get(self.active) if self.reader.memory else None
        d,v,vote=self.reader.examine(text,state)
        if not d.unresolved and not d.scene.gaps and v.state!='conflict' and self.reader.memory:
            self.topics[self.active]=d
        if d.unresolved:
            v.request=d.scene.gaps[0]
        return d,v,vote
