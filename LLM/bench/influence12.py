"""Separate the influence of graph recurrence from the shared contextual network and the cap."""
import json
import os

import numpy as np
from standard import ROOT, read, seal, digest
from experimental12 import RESULT
from language12 import trials

# ------------------------=
# FUNC: compare
# DESC: Replay identical caps on each fitted ablation and count paired answer changes against two controls.
# ------------------=
def compare():
    data = read(RESULT/'ablation.json')
    if data['model']!=digest(RESULT/'activation.json'):
        raise ValueError('activation weights changed')
    replay = read(RESULT/'scores.json')
    rows = trials()
    result = dict(activation=data['model'],replay=replay['build'],panels={})
    for key in ('causal','ecare-validation'):
        panel = [row for row in rows if row[0]==key]
        obs = data['results'][key]
        measured = replay['transfer'][key]
        if seal(panel)!=obs['keys'] or obs['keys']!=measured['keys']:
            raise ValueError('mismatched comparison')
        y = np.array([2*t-1 for _,_,t in panel])
        m = obs['margins']
        neural = np.array(m['neural'])
        arms = {k:neural+np.clip(v,-.1,.1) for k,v in m.items() if k in
                ('direct','one_hop','no_inhibition','no_reinforcement','candidate')}
        np.testing.assert_allclose(arms['candidate'],measured['margins'],atol=1e-6)
        arms['neural'] = neural
        success = arms['candidate']*y>0
        counts = {}
        for name,v in arms.items():
            correct = v*y>0
            counts[name] = dict(correct=int(correct.sum()),changed=int((np.sign(v)!=np.sign(arms['candidate'])).sum()),
                                wins=int((success&~correct).sum()),losses=int((~success&correct).sum()))
        result['panels'][key] = counts
    return result

if __name__=='__main__':
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    report = dict(build=out.name,**compare())
    print(report)
    (out/'influence.json').write_text(json.dumps(report,allow_nan=False,indent=2)+'\n')
