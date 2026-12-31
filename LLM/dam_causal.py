"""Calibrated competition between causal, lexical and contextual representations."""
import hashlib
import json
import math
import numpy as np
from acf.graph import Meter,Budget,canonical
from acf.native import concepts
from dam import PAIR

CHANNELS = ('r:context','b:causal','b:semantic','r:events')


# ------------------------=
# FUNC: evidence
# DESC: Compute bounded estimates for the same event with predictions oriented toward the first option.
# ------------------=
def evidence(reader,goal):
    if goal.output not in ('cause','effect') or len(goal.options)!=2 or goal.constraints or goal.forbidden:
        raise ValueError('causal comparison required')
    p,k = goal.intent,goal.output
    a,b = goal.options
    native,base = reader.native,reader.reader
    v = native.semantic(p)
    z = reader.fabric.maps.project('causal',v,Meter(Budget()),k=='cause')
    delta = native.semantic(a)-native.semantic(b)
    f = base.events.features(base.lex,base.net,k,p,a,b)
    corr = np.r_[f,base.graph.contrast(k,p,a,b)]@base.weights
    return np.array([f[-1]+np.clip(corr,-.1,.1),z@delta,v@delta,corr],dtype=float)


# ------------------------=
# FUNC: cues
# DESC: Condition on direction and disagreement, invariant to swapping the alternatives.
# ------------------=
def cues(goal,values):
    return (goal.output,'weak' if abs(values[0])<.3 else 'strong',
            *('agree'+str(i) if v*values[0]>0 else 'oppose'+str(i) for i,v in enumerate(values[1:])))


# ------------------------=
# FUNC: calibrate
# DESC: Estimate channel reliability by direction from independent alternative outcomes in the source split.
# ------------------=
def calibrate(samples):
    rows = {}
    for k in ('cause','effect'):
        data = [(v,y) for kind,v,y in samples if kind==k]
        x = np.stack([v for v,_ in data])
        signs = x*np.array([y for _,y in data])[:,None]
        scale = np.maximum(.001,np.sqrt((x*x).mean(0)))
        values = x/scale
        weight = np.linalg.solve(values.T@values+100*np.eye(len(CHANNELS)),values.T@np.array([y for _,y in data]))
        rows[k] = dict(scale=scale.tolist(),weight=weight.tolist(),
                       wins=(signs>0).sum(0).tolist(),losses=(signs<0).sum(0).tolist())
    return canonical(dict(version='0.1.0',pair=PAIR,rows=rows))


class Causal:
    # ------------------------=
    # FUNC: __init__
    # DESC: Reject unpaired calibrations and guard the profile's data-only trust boundary.
    # ------------------=
    def __init__(self,data,pin):
        if len(data)>4096 or hashlib.sha256(data).hexdigest()!=pin:
            raise ValueError('invalid calibration')
        obj = json.loads(data)
        if obj['pair']!=list(PAIR) or obj['version']!='0.1.0':
            raise ValueError('wrong bank')
        self.rows = obj['rows']
        for k in ('cause','effect'):
            x = np.asarray([self.rows[k][n] for n in ('scale','weight')])
            if x.shape!=(2,len(CHANNELS)) or not np.isfinite(x).all() or min(x[0])<=0:
                raise ValueError('bad head')

    # ------------------------=
    # FUNC: rank
    # DESC: Allow retrieved evidence to reweight alternatives without overriding verified or explicit facts.
    # ------------------=
    @staticmethod
    def rank(goal,values,prior=None,index=None):
        if values.shape!=(4,) or not np.isfinite(values).all():
            raise ValueError('bad evidence')
        if prior:
            row = prior.rows[goal.output]
            contributions = values/row['scale']*row['weight']
        else:
            contributions = np.array([values[0],0.,0.,0.])
        query = index.query(goal.output,cues(goal,values)) if index else None
        if query:
            biases = query.biases('r:compare')
            for i,k in enumerate(CHANNELS):
                contributions[i] += .18*biases.get(k,0.)*np.sign(values[i])
        score = float(contributions.sum())
        return score,query.trace if query else []


# ------------------------=
# FUNC: calibration
# DESC: Bind the compact causal prior to the independently verified offline training output.
# ------------------=
def calibration():
    from versions import ROOT
    with (ROOT/'bench/results/dam/causal-0.1.0.json').open('rb') as f:
        return Causal(f.read(4097),'70888c8c786714387eeef92741d1314005b46d097cb13c4155e649168a43e9a8')
