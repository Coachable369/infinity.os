"""Verified DAM feedback at the interpretation junction. No prompt text, names or answer keys."""
from dam_learning import observation
from dam_route import Index
from aca_graph import SOURCES

JUNCTION='r:aca304260d81aa6'
DECISIONS={s:'c:arb'+str(i) for i,s in enumerate(SOURCES)}

# ------------------------=
# FUNC: context
# DESC: Transfer reliability between graphs with similar structure, independent of the names.
# ------------------=
def context(c):
    d=c.discourse
    sc=d.scene
    return ('reference' if d.refs or d.unresolved else 'explicit',
            'chain' if len(sc.edges)>1 else 'simple',
            'guarded' if any(e.requires or e.negative for e in sc.edges) else 'plain',
            'evidenced' if c.result.evidence else 'indirect',
            'aligned' if sc.query and any(e.kind==sc.query.kind for e in sc.edges) else 'mixed')

# ------------------------=
# FUNC: feedback
# DESC: Propose a bounded observation. Only an independent verifier can sign it through DAM.
# ------------------=
def feedback(c,success,reference,domain='language'):
    if success and not c.viable:
        raise ValueError('cannot endorse unresolved structure')
    return observation(JUNCTION,DECISIONS[c.source],domain,'procedural',context(c),success,reference)

class Expertise:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind the aggregate to the authenticated model, namespace, policy and live revision.
    # ------------------=
    def __init__(self,db,domain='language'):
        self.index=Index(db)
        rev,_,rows=db.snapshot()
        if rev!=self.index.rev:
            raise ValueError('refresh profile')
        self.experience={}
        for m in rows:
            if (m.junction==JUNCTION and m.decision in DECISIONS.values() and m.domain==domain
                and m.kind=='procedural' and m.origin=='verified' and not m.contested):
                self.experience.setdefault((m.decision,m.terms),[]).append(m)

    # ------------------------=
    # FUNC: credit
    # DESC: Bound the effect of independent outcomes and prevent replay amplification across senders.
    # ------------------=
    def credit(self,c):
        self.index.check()
        rows=self.experience.get((DECISIONS[c.source],context(c)),())
        local=[m for m in rows if not m.source]
        active=local or rows
        return .12*sum(m.strength for m in active)/max(1,len(active))
