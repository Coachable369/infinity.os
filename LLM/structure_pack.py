"""Compile pose seeds and a symmetric lexical graph into the resident CPU checkpoint."""
import struct
import zipfile
import numpy as np
from concept_lexicon import SOURCE,SHA
from meaning_train import graph
from cognitive_bank import digest
from pose import cameras

# ------------------------=
# FUNC: dictionary
# DESC: Collapse dictionary sense links and both directions of thesaurus references into sorted word IDs.
# ------------------=
def dictionary():
    if digest(SOURCE)!=SHA:
        raise ValueError('unrecognized thesaurus')
    _,_,links,near,_,_=graph()
    with zipfile.ZipFile(SOURCE) as z:
        for line in z.read('files/mthesaur.txt').decode('latin1').splitlines():
            k,*v=line.lower().split(',')
            near[k].update(v)
    words=set()
    for d in (links,near):
        words.update(d)
        for row in d.values():
            words.update(row)
    names=sorted(w for w in words if w.isascii() and w.isalpha() and len(w)<=24)
    ids={w:i for i,w in enumerate(names)}
    edges=[]
    for d in (links,near):
        for a,row in d.items():
            if a in ids:
                i=ids[a]
                edges.extend((min(i,j)<<32)|max(i,j) for b in row if (j:=ids.get(b)) is not None and i!=j)
    keys=np.unique(np.array(edges,dtype='<u8'))
    return struct.pack('<I',len(names))+np.array(names,dtype='S24').tobytes()+keys.tobytes()

# ------------------------=
# FUNC: package
# DESC: Include complete 3D geometry and orthographic camera bases alongside the binary occupancy index.
# ------------------=
def package(models,table,route):
    points=np.array([np.pad(m,((0,11-len(m)),(0,0)),mode='edge') for m in models],dtype='i1')
    data=table.tobytes()+points.tobytes()+cameras().transpose(0,2,1).astype('<f4').tobytes()+dictionary()
    return struct.pack('<8s4I',b'ORBR08\0\0',route,*table.shape[:2],len(data))+data
