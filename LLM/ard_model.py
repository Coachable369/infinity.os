"""CPU-only relation alignment. Project local phrase features to a CAG-compatible role representation."""
import hashlib
from pathlib import Path
import numpy as np
from ard import encode,WIDTH
from ard_memory import LABELS
from cag import Frame


# ------------------------=
# FUNC: basis
# DESC: Encode concepts and their direction with shared anchors, never evaluation entity identifiers.
# ------------------=
def basis():
    vectors = []
    for label in LABELS:
        a,b = ('start','end') if label[0]!='-' else ('end','start')
        vectors.append(Frame('edge',relations=((a,label.lstrip('-'),b),)).encode())
    return np.stack(vectors)


class Projection:
    # ------------------------=
    # FUNC: __init__
    # DESC: Accept only a pinned, finite, fixed-size float32 inference checkpoint without pickle.
    # ------------------=
    def __init__(self,path,pin):
        with Path(path).open('rb') as stream:
            data = stream.read(2**21)
        if len(data)!=WIDTH*128*4 or hashlib.sha256(data).hexdigest()!=pin:
            raise ValueError('ARD projection integrity')
        self.weights = np.frombuffer(data,dtype='<f4').reshape(WIDTH,128)
        if not np.isfinite(self.weights).all() or np.max(abs(self.weights))>10:
            raise ValueError('ARD projection range')
        self.readout = np.linalg.pinv(basis().astype(float)).astype('f')

    # ------------------------=
    # FUNC: __call__
    # DESC: Read only active rows. Keep the top competing directions rather than treating a near tie as certainty.
    # ------------------=
    def __call__(self,span):
        vec = encode(span)
        active = np.flatnonzero(vec)
        latent = vec[active]@self.weights[active]
        logits = latent@self.readout
        return [(LABELS[i],float(np.clip(logits[i],0,1))) for i in np.argsort(-logits)[:3] if logits[i]>.02]


# ------------------------=
# FUNC: features
# DESC: Encode relation pairs for a learned composition decision without exposing the query or answer.
# ------------------=
def features(left,right):
    vocab = LABELS
    data = np.zeros((len(vocab),len(vocab)),dtype='f')
    data[vocab.index(left),vocab.index(right)] = 1.
    return data.ravel()


class Composition:
    # ------------------------=
    # FUNC: __init__
    # DESC: Learn which edge pairs support a consequence from verified development triples and counterexamples.
    # ------------------=
    def __init__(self,examples):
        self.counts = np.zeros((len(LABELS)**2,len(LABELS)+1),dtype='<i4')
        for a,b,c in examples:
            self.counts[int(features(a,b).argmax()),LABELS.index(c) if c else -1] += 1
        self.counts.setflags(write=False)

    # ------------------------=
    # FUNC: compose
    # DESC: Return only a unique experimentally supported label, including rejection as an outcome.
    # ------------------=
    def compose(self,a,b):
        v = features(a,b)@self.counts
        if v.max()<4 or v.max()<=.75*v.sum() or v.argmax()==len(LABELS):
            return None
        return LABELS[int(v.argmax())]

    # ------------------------=
    # FUNC: expand
    # DESC: Expand learned two-link predictions up to a bounded depth without an explicit transitivity table.
    # ------------------=
    def expand(self,scene):
        from dataclasses import replace
        from ard import Edge
        if scene.gaps or len(scene.edges)>48:
            return scene
        edges = {(e.source,e.kind,e.target):e for e in scene.edges if not e.negative and not e.requires}
        initial = list(edges.values())
        extra = []
        for _ in range(5):
            old = len(edges)
            for first in list(edges.values()):
                for last in initial:
                    if first.target!=last.source or first.source==last.target:
                        continue
                    kind = self.compose(first.kind,last.kind)
                    key = first.source,kind,last.target
                    if kind and key not in edges:
                        if len(edges)>=256:
                            return replace(scene,gaps=['Learned expansion limit'])
                        edges[key] = Edge(*key,min(first.score,last.score),'composition')
                        extra.append(edges[key])
            if len(edges)==old:
                break
        return replace(scene,edges=scene.edges+extra)


# ------------------------=
# FUNC: bridge
# DESC: Load the approved experimental composition counts without training inside evaluation.
# ------------------=
def bridge(path):
    with Path(path).open('rb') as f:
        raw = f.read(65537)
    if hashlib.sha256(raw).hexdigest()!='f2119641f241aad0e8170b8deb6afaeb42b8c541a8b30397aef794e8f896c37e':
        raise ValueError('composition pin')
    c = Composition([])
    c.counts = np.frombuffer(raw,dtype='<i4').reshape(c.counts.shape)
    return c
