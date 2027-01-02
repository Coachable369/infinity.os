"""Experimental four-roll evidence using a separately built local CPU worker."""
import math
import subprocess
from time import perf_counter_ns

from pose_reader import FRAME,parse_views
from reader_release import ROOT,digest
from semantic_reader import SemanticReader

BINARY=ROOT.parent/'build/ariaes/roll-review/release/ariaes-roll-review'


# ------------------------=
# FUNC: validate
# DESC: Reject malformed frames or interventions lacking agreement and overlap evidence.
# ------------------=
def validate(row):
    steps,prior,final,mass,repeats=row
    if (not all(map(math.isfinite,row)) or steps not in (0,4) or not 0<=mass<=1
            or repeats not in range(5)):
        raise ValueError('invalid rotation evidence')
    if final!=prior:
        expected=math.log(max(1e-25,6*mass))
        if not (steps==4 and prior*final<0 and math.isclose(final,expected,abs_tol=1e-5)
                and (mass>=6/7-1e-7 if final>0 else mass<=1/36+1e-7 and repeats>=2)):
            raise ValueError('unsupported rotation intervention')


# ------------------------=
# FUNC: compare
# DESC: Bind execution to an explicitly selected local build, returning results in original order.
# ------------------=
def compare(model,views,pin):
    if not 0<len(views)<=16384 or any(len(v)!=288 for v in views) or digest(BINARY)!=pin:
        raise ValueError('invalid roll worker or frame batch')
    data=subprocess.check_output([BINARY,model],input=b''.join(views))
    if len(data)!=FRAME.size*len(views):
        raise ValueError('incomplete rotation evidence')
    rows=list(FRAME.iter_unpack(data))
    for row in rows:
        validate(row)
    return rows


class RollReader:
    # ------------------------=
    # FUNC: __init__
    # DESC: Wrap the validated pose reader without writing to its version, profiles or checkpoints.
    # ------------------=
    def __init__(self,reader,pin):
        if digest(BINARY)!=pin:
            raise ValueError('unverified roll worker')
        self.reader=reader
        self.pin=pin
        self.traces=[]

    # ------------------------=
    # FUNC: interpret
    # DESC: Preserve standalone semantic checks when the optional image reviewer wraps the engine.
    # ------------------=
    def interpret(self,stem):
        return self.reader.interpret(stem)

    # ------------------------=
    # FUNC: batch
    # DESC: Preserve legacy decisions outside geometry and defer unsupported images to the original fallback.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384 or any(type(p)!=str or len(p)>8192 for p in prompts):
            raise ValueError('batch quota')
        views={i:v for i,p in enumerate(prompts) if (v:=parse_views(p))}
        r=self.reader
        if not views:
            values=r.batch(prompts)
            self.traces=r.traces
            return values
        if r.routing.index:
            r.routing.index.check()
        start=perf_counter_ns()
        rows=compare(r.parent.base.base.reader.command[1],[a for _,a in views.values()],self.pin)
        cost=(perf_counter_ns()-start)//len(rows)
        traces=[None]*len(prompts)
        for (i,(sign,_)),(steps,base,margin,mass,repeats) in zip(views.items(),rows,strict=True):
            if not base:
                continue
            change=base!=margin
            traces[i]=dict(called=True,route='geometry',reason='roll_consensus' if change else 'pose_retained',
                prior=sign*base,final=sign*margin,changed=change,candidate=sign*margin,lookups=0,retrieved=0,
                cycles=int(steps),unknown=0,lexical=0,specialists=[],bridges=[],ns=cost,
                amhr=dict(reason='geometry',changed=False),semantic=dict(reason='geometry'),
                pose=dict(views=int(steps),mass=mass,repeats=int(repeats),amortized_ns=cost))
        rest=[i for i,t in enumerate(traces) if t is None]
        if rest:
            SemanticReader.batch(r,[prompts[i] for i in rest])
            for i,t in zip(rest,r.traces,strict=True):
                traces[i]=t
        if r.routing.index:
            r.routing.index.check()
        self.traces=traces
        return [t['final'] for t in traces]
