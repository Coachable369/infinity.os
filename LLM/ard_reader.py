"""Explicitly opted-in ARD reader and relationship inspector. Baseline margins have priority."""
import json
from dataclasses import asdict
from pathlib import Path
from ard import extract,literal
from ard_memory import Experience,procedural
from ard_model import Projection
from ard_reason import infer,review,separate,choose,simulate
from ard_structure import frames,signature
from versions import ROOT

PIN = '9f534b2c8772ab6c390aaca46cdf41ab89406833fc04666f6eb2f9886c1ebc65'


# ------------------------=
# FUNC: trained
# DESC: Load the explicitly selected experimental projection, separate from the release registries.
# ------------------=
def trained(path):
    return Projection(path,PIN)


class Discovery:
    # ------------------------=
    # FUNC: __init__
    # DESC: Separate relation alignment, authorized episodic evidence, native checks and symbolic verification.
    # ------------------=
    def __init__(self,base,rank=literal,store=None,verify=True,reviewing=True,composition=None):
        self.base,self.verify,self.reviewing = base,verify,reviewing
        self.composition = composition
        self.rank = Experience(store,rank) if store else rank

    # ------------------------=
    # FUNC: examine
    # DESC: Analyze prose first and only then compare the predicted answer against supplied alternatives.
    # ------------------=
    def examine(self,text):
        stem,options = separate(text)
        scene = extract(stem,self.rank)
        proposed = self.composition.expand(scene) if self.composition else scene
        v = infer(proposed,False) if self.composition and not self.verify else infer(scene,self.verify)
        if self.composition and self.verify and scene.query and not scene.gaps:
            candidate = infer(proposed,False)
            v.stats['induced_edges'] = len(proposed.edges)-len(scene.edges)
            if v.state in ('supported','refuted') and candidate.value!=v.value:
                v.value,v.state,v.request = None,'ambiguous','Verify the intermediate relationship.'
        if self.base and self.verify and self.reviewing:
            if scene.samples and len(scene.probe)==1:
                d = procedural(self.base,scene)
                if d:
                    v.stats.update(cpp=d.path,cycles=d.stats['cycles'])
                    if v.value is None and v.state=='unsupported':
                        v.value,v.state = d.value[0],'cpp'
                    elif v.value is not None and v.value!=d.value[0]:
                        v.value,v.state = None,'ambiguous'
                        v.request = 'Supply another measurement to distinguish the procedures.'
            elif scene.query and not scene.gaps:
                review(self.base,scene,v)
        return scene,v,choose(stem,options,v)

    # ------------------------=
    # FUNC: batch
    # DESC: Extend supported abstentions only. Do not displace a previous decision or reinterpret failed safety checks.
    # ------------------=
    def batch(self,prompts):
        margins = list(self.base.batch(prompts))
        for i,(text,y) in enumerate(zip(prompts,margins,strict=True)):
            if not y and '?' in text and '. ' in text and ' A) ' in text:
                _,v,vote = self.examine(text)
                if vote and v.state in ('supported','refuted','hypothesis','cpp','conflict','insufficient'):
                    margins[i] = float(vote)
        return margins


# ------------------------=
# FUNC: explore
# DESC: Expose typed evidence, role confidence, alternatives and missing information on local CLI input.
# ------------------=
def explore(text,model,inputs=None):
    scene,v,vote = Discovery(None,model).examine(text)
    report = dict(scene=asdict(scene),concepts=[asdict(f) for f in frames(scene)],structure=signature(scene),
                  verdict=asdict(v),vote=vote)
    if inputs is not None:
        report['simulation'] = asdict(simulate(scene,inputs=inputs))
    return report


if __name__=='__main__':
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument('model',type=Path)
    parser.add_argument('description')
    parser.add_argument('--change',type=int,nargs='+')
    args = parser.parse_args()
    print(json.dumps(explore(args.description,trained(args.model),args.change),indent=2))
