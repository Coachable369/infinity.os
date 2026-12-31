"""Optional bounded, offline contextual route credit over a small pool of native experts."""
import numpy as np
from acf.native import unit
from acf.graph import Meter,Budget

class Policy:
    # ------------------------=
    # FUNC: __init__
    # DESC: Allocate only the declared expert IDs and one context prototype per expert.
    # ------------------=
    def __init__(self,experts):
        if not 1<=len(experts)<=32 or len(set(experts))!=len(experts) or any(type(i)!=int or not 0<=i<512 for i in experts):
            raise ValueError('invalid pool')
        self.experts = tuple(experts)
        self.reward = np.zeros(len(experts))
        self.state = np.zeros((len(experts),128))
        self.samples = 0

    # ------------------------=
    # FUNC: fit
    # DESC: Fit a ridge contextual reward model from an externally labeled offline training matrix.
    # ------------------=
    def fit(self,x,rewards):
        if (not 1<=len(x)<=4096 or x.shape!=(len(x),128) or rewards.shape!=(len(x),len(self.experts)) or
                not np.isfinite(x).all() or not np.isin(rewards,(-1,0,1)).all()):
            raise ValueError('invalid credit')
        self.samples = len(x)
        self.reward = rewards.mean(axis=0)
        self.state = np.linalg.solve(x.T@x+np.eye(128)*4,x.T@(rewards-self.reward)).T

    # ------------------------=
    # FUNC: select
    # DESC: Estimate contextual reward before running any specialist. Ignore labels and alternative texts.
    # ------------------=
    def select(self,x):
        if not self.samples or x.shape!=(128,) or not np.isfinite(x).all():
            raise ValueError('invalid policy')
        return self.experts[int(np.argmax(self.reward+self.state@unit(x)))]

# ------------------------=
# FUNC: project
# DESC: Read a directional association from one immutable expert residual using the fixed learned bridge.
# ------------------=
def project(native,maps,x,difference,expert):
    budget = Meter(Budget(experts=1,bridges=1))
    y = x if expert is None else native.apply(expert,x,budget)
    if y is None:
        return 0.
    z = maps.project('representation',unit(y),budget)
    if z is None:
        return 0.
    return float(z@difference)
