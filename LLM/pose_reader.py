"""Opt-in host reader for CPU rotation review on the immutable joint checkpoint."""
import math
import re
import struct
import subprocess
from time import perf_counter_ns

from semantic_reader import SemanticReader
from versions import ROOT

WORKER = ROOT.parent/'build/ariaes/pose-review/release/ariaes-pose-review'
GRID = re.compile(r'[.xyz]{12}(?:/[.xyz]{12}){11}')
LEVEL = bytes.maketrans(b'.xyz', bytes(range(4)))
FRAME = struct.Struct('<5f')


# ------------------------=
# FUNC: parse_views
# DESC: Accept only a direct same-object rotation question with two complete square rasters.
# ------------------=
def parse_views(text):
    if len(text)>512 or '/' not in text or not text.isascii() or '\n' in text or '\r' in text:
        return None
    stem,sep,options=text.lower().rpartition('?')
    if not sep or not re.search(r'\bsame\b.*\brotat\w*',stem) or re.search(r'\b(?:not|never|different|mirror\w*|reflect\w*)\b',stem):
        return None
    suffix=options.strip()
    if not re.fullmatch(r'a\) (?:yes b\) no|no b\) yes)\.?(?: answer a or b\.)?',suffix):
        return None
    grids=[s for s in stem.split() if s.count('/')==11]
    if len(grids)!=2 or not all(GRID.fullmatch(s) for s in grids):
        return None
    return (1 if suffix.startswith('a) yes') else -1,
            ''.join(grids).replace('/','').encode().translate(LEVEL))


# ------------------------=
# FUNC: review
# DESC: Enforce record counts and verify each proposed intervention before consuming it.
# ------------------=
def review(model,frames):
    raw=subprocess.check_output([WORKER,model],input=b''.join(frames))
    if len(raw)!=FRAME.size*len(frames):
        raise ValueError('incomplete pose response')
    rows=list(FRAME.iter_unpack(raw))
    for steps,base,margin,opposite,side in rows:
        if steps not in (0,1,2,4) or not all(map(math.isfinite,(base,margin,opposite,side))):
            raise ValueError('invalid pose response')
        if base!=margin and not (steps==4 and -math.log(6)<base<0 and margin==min(opposite,side)>math.log(3)):
            raise ValueError('unsupported pose change')
    return rows


class PoseReader(SemanticReader):
    # ------------------------=
    # FUNC: batch
    # DESC: Split supported geometric queries, retain the standard reader for all other inputs and uncertain rasters.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384 or any(type(q)!=str or len(q)>8192 for q in prompts):
            raise ValueError('batch quota')
        views={i:v for i,q in enumerate(prompts) if (v:=parse_views(q))}
        if not views:
            return super().batch(prompts)
        if self.routing.index:
            self.routing.index.check()
        started=perf_counter_ns()
        model=self.parent.base.base.reader.command[1]
        rows=review(model,[grid for sign,grid in views.values()])
        cost=(perf_counter_ns()-started)//len(rows)
        traces=[None]*len(prompts)
        for (i,(sign,_)),(steps,base,margin,opposite,side) in zip(views.items(),rows,strict=True):
            if not steps or not base:
                continue
            changed=base!=margin
            traces[i]=dict(called=True,route='geometry',reason='confirmed_rotation' if changed else 'joint_fit',
                prior=sign*base,final=sign*margin,changed=changed,candidate=sign*margin,
                lookups=0,retrieved=0,cycles=int(steps),unknown=0,lexical=0,specialists=[],bridges=[],ns=cost,
                amhr=dict(reason='geometry',changed=False),semantic=dict(reason='geometry'),
                pose=dict(views=int(steps),opposite=opposite if steps>=2 else None,
                          perpendicular=side if steps==4 else None,amortized_ns=cost))
        rest=[i for i,t in enumerate(traces) if t is None]
        if rest:
            super().batch([prompts[i] for i in rest])
            for i,t in zip(rest,self.traces,strict=True):
                traces[i]=t
        if self.routing.index:
            self.routing.index.check()
        self.traces=traces
        return [t['final'] for t in traces]


if __name__=='__main__':
    import sys
    from reader_dispatch import check_workers
    from ali_reader import cli
    check_workers()
    cli(sys.argv[1:],PoseReader)
