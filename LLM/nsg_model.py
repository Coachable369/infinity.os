"""Small CPU contextual encoder. Training corpora and assessment metadata are never loaded here."""
import hashlib
import re
from pathlib import Path
import numpy as np
import torch
from torch import nn
from torch.nn import functional as F
from ard_memory import LABELS

CLASSES=(*LABELS,'opened','-opened','supports','-supports','like','owns','-owns')
TAGS=('outside','entity','reference','property','person','object','quantifier','modifier')
WIDTH=128
SIZE=4096

# ------------------------=
# FUNC: tokens
# DESC: Keep modifier, numeral, polarity and boundary tokens and reject unsupported input explicitly.
# ------------------=
def tokens(s):
    if not isinstance(s,str) or len(s)>8192 or not s.isascii():
        raise ValueError('Use a shorter ASCII description.')
    words=re.findall(r"[A-Za-z][A-Za-z0-9_]*|[0-9]+|[^\s]",s)
    if len(words)>512 or any(len(t)>32 for t in words):
        raise ValueError('Split the description or shorten the names.')
    return words

# ------------------------=
# FUNC: bucket
# DESC: Use a stable feature namespace independent of Python hash randomization.
# ------------------=
def bucket(s):
    return 1+int.from_bytes(hashlib.blake2s(s.encode(),digest_size=4).digest(),'little')%(SIZE-1)

# ------------------------=
# FUNC: features
# DESC: Share morphology and shape while retaining lexical identity in a separate channel.
# ------------------=
def features(w):
    x=w.lower()
    base=re.sub(r'(ing|ed|es|s)$','',x)
    return [bucket('w'+x),bucket('b'+base),bucket('p'+x[:4]),bucket('s'+x[-3:]),
            bucket('case'+str(w[0].isupper())),bucket('type'+str(w.isalpha()))]

# ------------------------=
# FUNC: pack
# DESC: Pad bounded batches without cropping the input or crossing samples.
# ------------------=
def pack(samples):
    n=max(map(len,samples))
    if not 1<=n<=512 or not 1<=len(samples)<=128:
        raise ValueError('encoder batch quota')
    return torch.tensor([[features(w) for w in row]+[[0]*6]*(n-len(row)) for row in samples],device='cpu')

class Encoder(nn.Module):
    # ------------------------=
    # FUNC: __init__
    # DESC: Contextualize lexical cues with a local residual encoder and a bidirectional recurrent layer.
    # ------------------=
    def __init__(self):
        super().__init__()
        self.word=nn.Embedding(SIZE,32,padding_idx=0)
        self.pool=nn.Linear(192,64)
        self.local=nn.Conv1d(64,64,3,padding=1)
        self.context=nn.GRU(64,64,bidirectional=True,batch_first=True)
        self.tags=nn.Linear(WIDTH,len(TAGS))
        self.adapter=nn.Linear(WIDTH,WIDTH)
        self.relation=nn.Linear(WIDTH,len(CLASSES))
        self.reference=nn.Linear(WIDTH,3)

    # ------------------------=
    # FUNC: forward
    # DESC: Return contextual states with padding excluded from both recurrence directions.
    # ------------------=
    def forward(self,x):
        mask=x[:,:,0].ne(0)
        h=F.gelu(self.pool(self.word(x).flatten(-2)))*mask[:,:,None]
        h=h+F.gelu(self.local(h.transpose(1,2)).transpose(1,2))
        packed=nn.utils.rnn.pack_padded_sequence(h,mask.sum(1),batch_first=True,enforce_sorted=False)
        y=nn.utils.rnn.pad_packed_sequence(self.context(packed)[0],batch_first=True,total_length=x.size(1))[0]
        return y

    # ------------------------=
    # FUNC: project
    # DESC: Pool a candidate predicate independently of its two names.
    # ------------------=
    def project(self,x):
        y=self(x)
        z=y.sum(1)/x[:,:,0].ne(0).sum(1,keepdim=True)
        return torch.tanh(self.adapter(z))

# ------------------------=
# FUNC: cpu
# DESC: Fix local training and inference to reproducible CPU kernels.
# ------------------=
def cpu(seed=9182):
    torch.set_num_threads(2)
    torch.manual_seed(seed)
    torch.use_deterministic_algorithms(True)
    return Encoder().cpu()

# ------------------------=
# FUNC: write
# DESC: Serialize weights as raw little-endian float32 in the fixed module field order.
# ------------------=
def write(net,path):
    data=b''.join(v.detach().cpu().numpy().astype('<f4').tobytes() for v in net.parameters())
    with path.open('xb') as f:
        f.write(data)
    return hashlib.sha256(data).hexdigest()

# ------------------------=
# FUNC: restore
# DESC: Verify size, trusted digest, shapes and finite range without executable deserialization.
# ------------------=
def restore(path,pin):
    net=cpu()
    size=sum(p.numel()*4 for p in net.parameters())
    with Path(path).open('rb') as f:
        data=f.read(size+1)
    if len(data)!=size or hashlib.sha256(data).hexdigest()!=pin:
        raise ValueError('untrusted NSG checkpoint')
    offset=0
    with torch.no_grad():
        for p in net.parameters():
            v=np.frombuffer(data,dtype='<f4',count=p.numel(),offset=offset)
            if not np.isfinite(v).all() or abs(v).max()>30:
                raise ValueError('invalid NSG weights')
            p.copy_(torch.from_numpy(v.copy()).reshape(p.shape))
            offset+=4*p.numel()
    return net.eval()
