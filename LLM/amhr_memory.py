"""Independently authorized reconsideration outcomes, isolated from model generation."""
from pathlib import Path
import hashlib,json
from dam_learning import observation
from dam_route import Index

PIN='fc0de32352d65d26831f6ea03c7ff4f48ee1d9597e2c8533eeada867770d9fb7'
JUNCTION='r:retry'+PIN[:12]
ACTION='c:compose'

# ------------------------=
# FUNC: load_table
# DESC: Reject unapproved calibration parameters before use.
# ------------------=
def load_table(path=Path(__file__).with_name('amhr_policy.json')):
    with path.open('rb') as f:
        data=f.read(8193)
    if len(data)>8192 or hashlib.sha256(data).hexdigest()!=PIN:
        raise ValueError('unrecognized metacognitive policy')
    return json.loads(data)

# ------------------------=
# FUNC: proposal
# DESC: Emit only typed evidence proposals for a separate authorized DAM verifier.
# ------------------=
def proposal(trace,improved,reference,domain='language'):
    if not trace['reconsidered'] or improved and not trace['verified']:
        raise ValueError('no verified alternative')
    return observation(JUNCTION,ACTION,domain,'procedural',tuple(trace['context']),improved,
                       reference,min(1.,trace['steps']/10))

class Routing:
    # ------------------------=
    # FUNC: __init__
    # DESC: Read trusted local outcomes within the caller's authorized domain.
    # ------------------=
    def __init__(self,db=None,domain='language'):
        self.table=load_table()
        self.index=Index(db) if db else None
        self.credits={}
        if self.index:
            for m in self.index.rows.get(JUNCTION,((),None))[0]:
                if (m.domain==domain and m.decision==ACTION and m.origin=='verified' and m.kind=='procedural'
                    and not m.source and not m.contested):
                    self.credits[m.terms]=m.strength

    # ------------------------=
    # FUNC: estimate
    # DESC: Use a conservative fallback outside calibrated contexts.
    # ------------------=
    def estimate(self,key):
        row=self.table.get(' '.join(key))
        if row is None:
            a,b,_=self.table['global']
            return a,b,.5
        return tuple(row)

    # ------------------------=
    # FUNC: credit
    # DESC: Invalidate routing influence after any profile revision.
    # ------------------=
    def credit(self,key):
        if self.index:
            self.index.check()
        return self.credits.get(key,0.)
