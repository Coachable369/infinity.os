"""Verified linguistic overlays. No changes to the embedded tokenizer, release bank or user journal schema."""
from dataclasses import dataclass
from functools import lru_cache
import hashlib,re,zipfile
from dam_learning import observation
from dam_route import Index
from cag_model import SOURCE,WORDNET,links
from ard_memory import context,LABELS

KINDS=tuple(dict.fromkeys((*LABELS,'faster','-faster','opened','-opened','owns','-owns','supports','-supports',
       'like','person','object','scale','double','sort','reverse','difference','add','subtract')))
PREFIX='r:language1'

# ------------------------=
# FUNC: variants
# DESC: Generate bounded alternatives without treating spelling proximity as proof.
# ------------------=
def variants(w):
    options=[w]
    for suffix in ('ies','ing','es','ed','s','er','est'):
        if w.endswith(suffix) and len(w)>len(suffix)+2:
            root=w[:-len(suffix)]
            options.extend([root+'y'] if suffix=='ies' else [root])
            if suffix in ('ed','ing','er','est'):
                options.append(root+'e')
                if root[-1]==root[-2]:
                    options.append(root[:-1])
    return tuple(dict.fromkeys(options))

@lru_cache(maxsize=1)
# ------------------------=
# FUNC: nouns
# DESC: Use local dictionary lexicographer types for indirect references without retaining text.
# ------------------=
def nouns():
    if hashlib.sha256(SOURCE.read_bytes()).hexdigest()!=WORDNET:
        raise ValueError('dictionary integrity')
    out={}
    with zipfile.ZipFile(SOURCE) as z:
        for line in z.open('wordnet/data.noun'):
            if line.startswith(b' '):
                continue
            fields=line.split(b' | ',1)[0].split()
            cat=int(fields[1])
            if cat==18 or cat in (3,5,6,8,13,17,20,27):
                for raw in fields[4:4+2*int(fields[3],16):2]:
                    if raw.isalpha():
                        out.setdefault(raw.decode('ascii').lower(),set()).add(1 if cat==18 else 2)
    return {k:next(iter(v)) for k,v in out.items() if len(v)==1}

# ------------------------=
# FUNC: proposal
# DESC: Create an unsigned data-only teaching proposal for the existing independent verifier.
# ------------------=
def proposal(span,concept,reference,domain='language',success=True):
    if concept not in KINDS or concept=='unknown':
        raise ValueError('invalid linguistic claim')
    return observation(PREFIX,'c:sense'+str(KINDS.index(concept)),domain,'semantic',
                       context(span),success,reference)

@dataclass(frozen=True)
class Meaning:
    concept: str
    source: str
    evidence: str
    confidence: float
    verified: bool

class Vocabulary:
    # ------------------------=
    # FUNC: __init__
    # DESC: Scope approved meanings to a particular live journal revision and domain.
    # ------------------=
    def __init__(self,store=None,domain='language'):
        self.index=Index(store) if store else None
        self.domain=domain
        self.entries={}
        self.hits=self.calls=0
        if store:
            rev,_,items=store.snapshot()
            if rev!=self.index.rev:
                raise ValueError('stale profile')
            for m in items:
                if (m.junction!=PREFIX or m.kind!='semantic' or m.origin!='verified'
                    or m.domain!=domain or not re.fullmatch('c:sense[0-9]{1,2}',m.decision)):
                    continue
                pos=int(m.decision[7:])
                if pos>=len(KINDS) or m.decision!='c:sense'+str(pos):
                    continue
                self.entries.setdefault(m.terms,[]).append((KINDS[pos],m))

    # ------------------------=
    # FUNC: resolve
    # DESC: An explicit contradiction blocks backing off to a weaker approximate match.
    # ------------------=
    def resolve(self,span):
        if not self.index:
            return None
        self.index.check()
        self.calls+=1
        try:
            terms=context(span)
        except ValueError:
            return None
        matches=self.entries.get(terms,[])
        if not matches:
            matches=[entry for form in variants(terms[0])[1:] for entry in self.entries.get((form,*terms[1:]),())]
        if not matches:
            return None
        self.hits+=1
        if len({k for k,m in matches})!=1 or any(m.contested or m.losses>=m.wins for k,m in matches):
            return Meaning('unknown','disputed','',0.,False)
        k,m=max(matches,key=lambda row:row[1].last)
        return Meaning(k,m.source or 'local',m.evidence,float(m.strength),True)

    # ------------------------=
    # FUNC: inspect
    # DESC: Keep provisional hypotheses, opposites and signed evidence distinct.
    # ------------------=
    def inspect(self,span,clue=None):
        meaning=self.resolve(span)
        if meaning:
            return meaning
        if clue and clue in KINDS:
            return Meaning(clue,'context','',.3,False)
        return Meaning('unknown','unresolved','',0.,False)

# ------------------------=
# FUNC: lexical_relation
# DESC: Return ambiguity and opposition separately from synonym evidence.
# ------------------=
def lexical_relation(a,b,lex):
    first=next((w for w in variants(a) if w in lex.senses),a)
    second=next((w for w in variants(b) if w in lex.senses),b)
    x=lex.features(first,second)
    return dict(opposite=bool(x[2]),shared=bool(x[1] and not x[2]),ambiguous=bool(
        len(lex.senses.get(first,()))>1 or len(lex.senses.get(second,()))>1))
