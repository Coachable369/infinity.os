"""Experimental CPU reader and JSON semantic debugger. No registry writes or global conversation."""
from dataclasses import asdict
import json
from nsg import Grounding,models,Discourse,torch,pack,tokens,re
from ard_reason import infer,separate,choose,Goal,Budget
from ard_structure import frames
from ard_memory import procedural,Experience
from ard_model import bridge
from ard_reader import Discovery,trained
from cag_model import load
from cag_route import Reader
from versions import ROOT
import reader_release

# ------------------------=
# FUNC: open_reader
# DESC: Load the pinned experimental layers on top of the read-only release.
# ------------------=
def open_reader():
    path,release=reader_release.resolve()
    base=reader_release.load(path/'training.json',release['profile'])
    p,=(ROOT/'runs').glob('*-48914')
    c,=(ROOT/'runs').glob('*-48978')
    return Discovery(Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True),
                     trained(p/'projection.bin'),composition=bridge(c/'bridge.bin'))

class SemanticReader:
    # ------------------------=
    # FUNC: __init__
    # DESC: Allocate one private discourse scope per caller.
    # ------------------=
    def __init__(self,parent,pair,store=None,*,memory=True,bridges=True,alone=False,control=None):
        self.parent=parent
        self.lang=Grounding(pair,store,control)
        self.memory=memory
        self.bridges=bridges
        self.alone=alone
        self.invoked=0

    # ------------------------=
    # FUNC: examine
    # DESC: Use role direction and CAG relations to select a native specialist and lexical bridge.
    # ------------------=
    def examine(self,text,state=None):
        self.invoked+=1
        stem,opts=separate(text)
        rank=self.lang.rank
        used=getattr(rank,'used',0)
        d=self.lang.parse(stem,state if self.memory else None)
        sc=d.scene
        v=infer(sc,not self.alone,getattr(self.lang,"ordered",()))
        v.stats.update(experience=getattr(rank,'used',0)-used)
        return self.finish(stem,opts,d,v)

    # ------------------------=
    # FUNC: finish
    # DESC: Execute the shared native review once on a prepared, verified discourse graph.
    # ------------------=
    def finish(self,stem,opts,d,v):
        sc=d.scene
        if not self.alone and self.parent and not sc.gaps:
            engine=self.parent.base
            if sc.samples:
                result=procedural(engine,sc)
                if result:
                    v.stats.update(cpp=result.path,cycles=result.stats['cycles'])
                    if v.value is None and v.state=='unsupported':
                        v.value,v.state=result.value[0],'cpp'
                    elif v.value!=result.value[0]:
                        v.value,v.state,v.request=None,'ambiguous','Provide another measured pair.'
            elif sc.query and sc.edges:
                q=sc.query
                native=engine.base.fabric.native
                frame=frames(sc)[-1]
                # Ground the first actual supporting fact, not a possibly unrelated last sentence.
                if v.evidence:
                    frame=frames(sc)[sc.edges.index(v.evidence[0])]
                x=frame.encode()
                idx=native.route(x)
                y=native.apply(idx,x)
                if y is None:
                    raise RuntimeError('No specialist response')
                goal=Goal(f'{q.source} {q.kind} {q.target}',(q.target,q.source),
                          'choice' if q.kind=='causes' else 'analogy','relations',
                          examples=tuple((e.source,e.target) for e in v.evidence[:8]))
                review=engine.activate(goal,frame=frame,mode='full' if self.bridges else 'goal',
                                       budget=Budget(steps=4,experts=3,activations=32))
                v.stats.update(specialists=[idx,*review.stats['specialists']],cycles=review.stats['cycles'],
                               bridges=review.stats['bridges_used'],review=review.index,
                               response_norm=float(y@y))
        if (v.state=='unknown' and sc.query and not sc.gaps and sc.edges and
                re.search(r'\b(evidence|established|supported|justified)\b',stem.lower().rsplit('.',1)[-1])):
            v.state='insufficient'
        vote=choose(stem,opts,v)
        return d,v,vote

    # ------------------------=
    # FUNC: batch
    # DESC: Preserve prior signed decisions. Resolve open polar questions in the experimental reader.
    # ------------------=
    def batch(self,prompts):
        values=list(self.parent.batch(prompts))
        for i,text in enumerate(prompts):
            if not values[i] and set(separate(text)[1])=={'yes','no'}:
                values[i]=float(self.examine(text)[2])
        return values

    # ------------------------=
    # FUNC: dialogue
    # DESC: Commit clear observations only to ephemeral state. No durable learning from model output.
    # ------------------=
    def dialogue(self,turns):
        state=None
        for turn in turns:
            d,v,vote=self.examine(turn,state)
            if not d.scene.gaps and not d.unresolved and v.state!='conflict':
                state=d
            yield d,v,vote

if __name__=='__main__':
    import argparse
    cli=argparse.ArgumentParser()
    cli.add_argument('turn',nargs='+')
    args=cli.parse_args()
    parent=open_reader()
    try:
        for d,v,vote in SemanticReader(parent,models()).dialogue(args.turn):
            print(json.dumps(dict(state=asdict(d),verdict=asdict(v),vote=vote,
                            response=v.request if v.value is None else v.value),indent=2))
    finally:
        parent.base.base.close()
