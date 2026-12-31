"""Deterministic camera bases for pose retrieval and native layout checks."""
import numpy as np

# ------------------------=
# FUNC: cameras
# DESC: Sample a common set of orientations for all models, preserving handedness.
# ------------------=
def cameras():
    import itertools
    from structure_train import SEED
    rng=np.random.default_rng(SEED)
    orientations=[]
    for p in itertools.permutations(np.eye(3)):
        for signs in itertools.product([-1,1],repeat=3):
            m=np.array(p)*signs
            if np.linalg.det(m)>0:
                orientations.append(m)
    n=96
    yaw=rng.uniform(.38,1.18,n)
    pitch=rng.uniform(.25,.89,n)
    roll=rng.uniform(-.56,.56,n)
    roll[:12]=0
    u=np.stack([np.cos(yaw),np.sin(yaw),np.zeros(n)],1)
    v=np.stack([-np.sin(yaw)*np.sin(pitch),np.cos(yaw)*np.sin(pitch),np.cos(pitch)],1)
    cams=np.stack([u*np.cos(roll[:,None])+v*np.sin(roll[:,None]),
                   v*np.cos(roll[:,None])-u*np.sin(roll[:,None])],2)
    return (np.array(orientations)[:,None]@cams).reshape(-1,3,2).astype('f')
