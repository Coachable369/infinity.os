"""Package reciprocal Moby cross-references as lexical evidence. No prompts or labels are read."""
import os
import struct
import zipfile
from pathlib import Path
import torch
from versions import ROOT, read
from core_train import digest

SOURCE=Path("build/ariaes/moby3202.zip")
SHA='3a54e61dd3b4153313e00c3113bda1e939af505d1336a350a0fd93a80538a6d8'

# ------------------------=
# FUNC: reciprocal
# DESC: Keep only mutually listed single words in the existing vocabulary, in canonical order.
# ------------------=
def reciprocal(words):
    if digest(SOURCE)!=SHA:
        raise ValueError('Moby II source mismatch')
    ids={w:i for i,w in enumerate(words)}
    links={}
    with zipfile.ZipFile(SOURCE) as archive:
        for line in archive.read("files/mthesaur.txt").decode("latin1").splitlines():
            a,*row=line.lower().split(',')
            if a in ids:
                links[ids[a]]={ids[w] for w in row if w in ids}
    pairs=sorted((i<<32)|j for i in links for j in links[i] if i<j and i in links.get(j,()))
    return struct.pack('<%dQ'%len(pairs),*pairs)

# ------------------------=
# FUNC: attach
# DESC: Rebind unchanged expert matrices to the enriched vocabulary without rewriting a promoted artifact.
# ------------------=
def attach(candidate):
    import json
    from versions import current
    meta=read(candidate/'core.json')
    info=meta['language']
    src=ROOT/'runs'/info['build']/'meaning.pt'
    if (digest(src)!=info['optimizer_sha256'] or digest(candidate/'ariaes.bin')!=meta['backbone_sha256']
        or digest(candidate/'core.bin')!=meta['sha256'] or meta['parent_sha256']!=current()['bank']
        or any(v['build']==candidate.name for k in ('versions','candidates','rejected') for v in read()[k].values())):
        raise ValueError('unverified or registered candidate')
    state=torch.load(src,map_location='cpu',weights_only=True)
    pairs=reciprocal(state['vocab'])
    model=(candidate/'ariaes.bin').read_bytes()
    if model[20:28]!=b'ORBR05\0\0':
        raise ValueError('unexpected package')
    (candidate/'ariaes.bin').write_bytes(model[:20]+struct.pack('<I',len(pairs)//8)+pairs+model[20:])
    backbone=digest(candidate/'ariaes.bin')
    with (candidate/'core.bin').open('r+b') as f:
        f.seek(20)
        f.write(bytes.fromhex(backbone))
    meta.update(backbone_sha256=backbone,sha256=digest(candidate/'core.bin'))
    meta['concepts'].update(reciprocal=len(pairs)//8,source=SHA,pack_build=os.environ['INFINITY_BUILD_ID'])
    (candidate/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')
    print(len(pairs)//8,meta['sha256'])

if __name__=='__main__':
    import sys
    attach(ROOT/'runs'/sys.argv[1])
