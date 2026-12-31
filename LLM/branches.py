"""Generate Y and T skeletons with one bend or repeated equal-length bends, independently of the image panel."""
import itertools
import numpy as np
from structure_train import atlas

# ------------------------=
# FUNC: branches
# DESC: Grow simply connected three-arm skeletons and quotient by the proper cube group.
# ------------------=
def branches():
    eye=np.eye(3,dtype=int)
    rotations=np.array([m for p in itertools.permutations(eye)
                        for s in itertools.product([-1,1],repeat=3)
                        if np.linalg.det(m:=np.array(p)*s)>0])
    seen=set()
    arms=np.concatenate([eye,-eye])
    for a,b,c,d,e in itertools.product(range(1,5),range(1,5),range(1,5),range(4),range(4)):
        if a+b+c+d+e>15:
            continue
        if max(a,b,c)>3 or a+b+c+d+e>10 or (d and e):
            if not (d==e and d>0 and min(a,b,c)>=2 and max(a,b,c)-min(a,b,c)<=1 and d in (a,b,c)):
                continue
        if d and e and abs(a-c)>1:
            continue
        for u,v in itertools.product([0,2,3,5] if d else [0],[1,2,4,5] if e else [1]):
            pts=[x*eye[0] for x in range(-a,b+1)]
            pts.extend(x*eye[1] for x in range(1,c+1))
            pts.extend(c*eye[1]+x*arms[u] for x in range(1,d+1))
            pts.extend(b*eye[0]+x*arms[v] for x in range(1,e+1))
            pts=np.array(pts)
            if len(set(map(tuple,pts)))!=len(pts) or np.sum(np.abs(pts[:,None]-pts).sum(2)==1)!=2*(len(pts)-1):
                continue
            matrix=pts@rotations
            key=min(map(tuple,np.sort((matrix-matrix.min(1,keepdims=True))@[256,16,1],1)))
            if key not in seen:
                seen.add(key)
                yield pts

# ------------------------=
# FUNC: pack
# DESC: Extend the resident projection table with branched skeletons using the same camera bases.
# ------------------=
def pack(route):
    import struct
    shapes=list(branches())
    masks=atlas(shapes)
    pts=np.array([np.pad(m,((0,16-len(m)),(0,0)),mode='edge') for m in shapes],dtype='i1')
    data=masks.tobytes()+pts.tobytes()
    return struct.pack('<8sII',b'ORBR09',route,len(data))+data,len(shapes)
