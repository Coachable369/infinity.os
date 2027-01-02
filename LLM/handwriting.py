"""Verified MNIST input for resident CPU image inference."""
from pathlib import Path
import gzip
import hashlib
import numpy as np

FILES={
    'train-images-idx3-ubyte':'440fcabf73cc546fa21475e81ea370265605f56be210a4024d2ca8f203523609',
    'train-labels-idx1-ubyte':'3552534a0a558bbed6aed32b30c495cca23d567ec52cac8be1a0730e8010255c',
    't10k-images-idx3-ubyte':'8d422c7b0a1c1c79245a5bcf07fe86e33eeafee792b84584aec276f5a2dbc4e6',
    't10k-labels-idx1-ubyte':'f7ae60f92e00ec6debd23a6088c31dbd2371eca3ffa0defaefb259924204aec6',
}
# ------------------------=
# FUNC: digits
# DESC: Authenticate the requested split and convert each 2x2 area to a four-bit intensity.
# ------------------=
def digits(split):
    values=[]
    n={'train':60000,'t10k':10000}[split]
    for kind,header in [('images-idx3-ubyte',16),('labels-idx1-ubyte',8)]:
        name=split+'-'+kind
        raw=(Path('build/ariaes/digits')/(name+'.gz')).read_bytes()
        if hashlib.sha256(raw).hexdigest()!=FILES[name]:
            raise ValueError('changed handwriting data')
        values.append(np.frombuffer(gzip.decompress(raw),np.uint8,offset=header))
    x,y=values
    x=x.reshape(n,14,2,14,2).sum((2,4),dtype=np.uint16)
    return ((x+34)//68).astype(np.uint8),y.reshape(n)
