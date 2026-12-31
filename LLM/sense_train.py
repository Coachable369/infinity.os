"""Derive sparse high-confidence lexical residuals from the parent dictionary training edges."""
import json
import os
import struct
import torch
from versions import current,paths,read,ROOT
from core_train import digest
from meaning_train import graph

# ------------------------=
# FUNC: train
# DESC: Recover direct dictionary relations that a dense embedding averaged across multiple senses.
# ------------------=
def train():
    torch.set_num_threads(3)
    parent=read(paths(current())[0]/'core.json')['language']
    src=ROOT/'runs'/parent['build']
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    if digest(src/'meaning.pt')!=parent['optimizer_sha256'] or digest(src/'meaning.bin')!=parent['sha256']:
        raise ValueError('changed parent')
    state=torch.load(src/'meaning.pt',map_location='cpu',weights_only=True)
    ids={w:i for i,w in enumerate(state['vocab'])}
    _,_,links,_,_,opposites=graph()
    same={tuple(sorted((ids[a],ids[b]))) for a in links for b in links[a] if a!=b}
    opposed={tuple(sorted((ids[a],ids[b]))) for a,b in opposites if a in ids and b in ids and a!=b}
    edges=torch.tensor(sorted(same^opposed))
    targets=torch.tensor([float(tuple(p) in same) for p in edges.tolist()])
    # Fit a two-class prior using the previous frozen representations as the initial decision.
    i,j=edges.T
    d=((state['table'][i]*state['table'][j]).sum(1)-.32)*12
    c=((state['vectors'][i]*state['vectors'][j]).sum(1)-parent['context']['selected']['cut'])*8
    baseline=torch.maximum(c,d)
    residual=torch.zeros(2,requires_grad=True)
    opt=torch.optim.Adam([residual],lr=.12)
    history=[]
    for step in range(81):
        margin=baseline+residual[targets.long()]
        loss=torch.nn.functional.binary_cross_entropy_with_logits(margin,targets)
        if step%20==0:
            history.append(dict(step=step,loss=loss.item(),accuracy=float(((margin>0)==targets).float().mean())))
        if step==80:
            break
        opt.zero_grad()
        (loss+.005*residual.square().sum()).backward()
        opt.step()
    changes=residual.detach()
    if not torch.isfinite(changes).all() or not changes[0]<0<changes[1]:
        raise ValueError('invalid residuals')
    # Store the shared residuals once with one unsigned relation bit per sorted pair.
    keys=((i<<33)|(j<<1)|targets.long()).numpy().astype('<u8')
    raw=(src/'meaning.bin').read_bytes()
    if raw[:8]!=b'ORBL03\0\0':
        raise ValueError('unexpected parent')
    (out/'meaning.bin').write_bytes(b'ORBL04\0\0'+struct.pack('<Iff',len(keys),*changes.tolist())+keys.tobytes()+raw[8:])
    state.update(residual=changes,residual_optimizer=opt.state_dict())
    torch.save(state,out/'meaning.pt')
    info=dict(parent,build=out.name,parent=parent['sha256'],sha256=digest(out/'meaning.bin'),
              optimizer_sha256=digest(out/'meaning.pt'),senses=dict(training=history,effects=changes.tolist(),
              positive=len(same-opposed),negative=len(opposed-same),conflicts=len(same&opposed)))
    (out/'training.json').write_text(json.dumps(info,indent=2,allow_nan=False)+'\n')
    print(info['senses'])

if __name__=='__main__':
    train()
