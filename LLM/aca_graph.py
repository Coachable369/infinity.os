"""Bounded competing semantic graphs. No answer options or specialist calls in candidate generation."""
from dataclasses import asdict,dataclass
from time import perf_counter_ns
from collections import Counter
import re
from ard import literal
from ard_reason import infer,choose,separate
from nsg import Grounding
from ali_language import Language

SOURCES=('ALI','vocab','NSG','dictionary','synthesis')
UNSAFE={'ambiguous','conflict','missing'}

@dataclass
class Interpretation:
    source:str
    discourse:object
    result:object
    elapsed:int
    evidence:list
    hits:int
    lookups:int

    @property
    # ------------------------=
    # FUNC: confidence
    # DESC: Score the weakest contributing edge including the query binding.
    # ------------------=
    def confidence(self):
        sc=self.discourse.scene
        edges=list(self.result.evidence or sc.edges)
        if sc.query:
            edges.append(sc.query)
        return min((float(e.score) for e in edges),default=0.)

    @property
    # ------------------------=
    # FUNC: viable
    # DESC: Never use a high score to erase conflicting, incomplete or unresolved evidence.
    # ------------------=
    def viable(self):
        d=self.discourse
        return not (d.scene.gaps or d.unresolved or self.result.state in UNSAFE or
                    (d.scene.query and self.confidence<.51) or any(not m.verified for m in self.evidence))

    # ------------------------=
    # FUNC: audit
    # DESC: Expose bounded typed facts and support separately from any choice rendering.
    # ------------------=
    def audit(self):
        d=self.discourse
        sc=d.scene
        return dict(source=self.source,entities=d.mentions,refs=d.refs,properties=sc.properties,
                    edges=[asdict(e) for e in sc.edges],query=asdict(sc.query) if sc.query else None,
                    facts=sc.facts,uncertain=sc.gaps,proof=[asdict(e) for e in self.result.evidence],
                    provenance=[asdict(m) for m in self.evidence],hits=self.hits,lookups=self.lookups,
                    state=self.result.state,confidence=self.confidence,valid=self.viable,ns=self.elapsed)

# ------------------------=
# FUNC: graph
# DESC: Build a private discourse branch and test implications without running any experts.
# ------------------=
def graph(lang,source,stem,state):
    start=perf_counter_ns()
    rank=lang.rank
    hits=getattr(rank,'used',0)
    lex=getattr(lang,'lex',None)
    before=(lex.calls,lex.hits) if lex else (0,0)
    d=lang.parse(stem,state)
    sc=d.scene
    v=infer(sc,True,Language.ordered)
    if (v.state=='unknown' and sc.query and not sc.gaps and sc.edges and
          re.search(r'\b(evidence|established|supported|justified)\b',stem.lower().rsplit('.',1)[-1])):
        v.state='insufficient'
    return Interpretation(source,d,v,perf_counter_ns()-start,list(getattr(lang,'evidence',())),
                   getattr(rank,'used',0)-hits+(lex.hits-before[1] if lex else 0),lex.calls-before[0] if lex else 0)

class Branches:
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep alternatives private to a single authenticated owner and journal revision.
    # ------------------=
    def __init__(self,ali,pair,store=None,domain='language'):
        self.engines={'ALI':ali,'vocab':Language(pair,store,binding=False,domain=domain),
                      'NSG':Grounding(pair,store),'dictionary':Language(pair,store,control=literal,domain=domain)}
        for lang in self.engines.values():
            lang.scope=ali.scope
        self.merged=Language(pair,store,control=self.consensus,domain=domain)
        self.merged.scope=ali.scope
        self.cache={}

    # ------------------------=
    # FUNC: consensus
    # DESC: Recombine compatible signed predicate proposals before binding each argument pair.
    # ------------------=
    def consensus(self,span):
        if span not in self.cache:
            groups=Counter()
            for name in ('ALI','vocab','dictionary'):
                ranked=self.engines[name].rank(span)
                if ranked and ranked[0][0]!='unknown':
                    k,p=ranked[0]
                    groups[k]+=p
            best=groups.most_common(2)
            self.cache[span]=[] if not best or len(best)>1 and best[0][1]-best[1][1]<.25 else [
                                (best[0][0],min(.99,best[0][1]))]
        return self.cache[span]

    # ------------------------=
    # FUNC: candidates
    # DESC: Escalate disagreement once and discard all temporary rankings at the request boundary.
    # ------------------=
    def candidates(self,text,state=None,budget=5):
        if not 1<=budget<=5:
            raise ValueError('branch quota')
        stem=separate(text)[0]
        self.cache={}
        result=[]
        try:
            for name,engine in self.engines.items():
                if len(result)>=budget:
                    break
                item=graph(engine,name,stem,state)
                result.append(item)
                if name=='ALI' and (item.discourse.unresolved or any(not m.verified for m in item.evidence)
                                    or item.result.state=='conflict'):
                    break
                if len(result)==2 and budget<5 and equivalent(*result) and item.viable:
                    break
            if budget==5 and len(result)==4:
                result.append(graph(self.merged,'synthesis',stem,state))
            return result
        finally:
            self.cache.clear()

# ------------------------=
# FUNC: equivalent
# DESC: Check graph agreement including direction, constraints and negation.
# ------------------=
def equivalent(a,b):
    x,y=a.discourse.scene,b.discourse.scene
    return (x.edges==y.edges and x.query==y.query and x.facts==y.facts and x.gaps==y.gaps
            and x.samples==y.samples and x.probe==y.probe and a.discourse.refs==b.discourse.refs)
