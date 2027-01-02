"""Pair the promoted checkpoint with two independently trained CPU heads."""
from bench.archive_paths import run_file
import json
import os
import shutil
import struct
import sys
from versions import current,paths,ROOT,read
from core_train import digest

# ------------------------=
# FUNC: assemble
# DESC: Verify the promoted parent and optimizer digests, then bind the replacement heads to a new bank.
# ------------------=
def assemble(vision,words):
    active=current()
    base,model=paths(active)
    meta=read(base/'core.json')
    visual,language=[read(d/'training.json') for d in (vision,words)]
    encoder=ROOT/'runs'/active['encoder']
    for path,expected in [(run_file(model),active['model']),(base/'core.bin',active['bank']),
                          (base/'state.pt',active['optimizer']),(encoder/'state.pt',active['encoder_optimizer']),
                          (vision/'vision.bin',visual['sha256']),(vision/'state.pt',visual['optimizer_sha256']),
                          (words/'meaning.bin',language['sha256']),(words/'meaning.pt',language['optimizer_sha256'])]:
        if digest(path)!=expected:
            raise ValueError('changed artifact')
    if any(x['device']!='cpu' for x in (meta,visual,language)):
        raise ValueError('wrong parent or device')
    raw=(run_file(model)).read_bytes()
    magic,n,m=struct.unpack_from('<8sII',raw)
    if magic==b'ORBR04\0\0':
        start=20
        for key,head in [('spatial',visual),('language',language)]:
            parent=meta[key]['sha256']
            if head['sha256']!=parent and head.get('parent')!=parent:
                raise ValueError('wrong extension parent')
    elif magic==b'ORBR03\0\0' and raw[16+n+m:].startswith(b'ORBV01\0\0') and visual['parent']==meta['spatial']['sha256']:
        start=16
    else:
        raise ValueError('unexpected parent')
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    view=(vision/'vision.bin').read_bytes()
    bundle=struct.pack('<8sIII',b'ORBR04\0\0',n,m,len(view))+raw[start:start+n+m]+view+(words/'meaning.bin').read_bytes()
    (out/'ariaes.bin').write_bytes(bundle)
    backbone=digest(out/'ariaes.bin')
    if sys.platform=='darwin':
        import subprocess
        subprocess.run(['cp','-c',base/'core.bin',out/'core.bin'],check=True)
    else:
        shutil.copyfile(base/'core.bin',out/'core.bin')
    with (out/'core.bin').open('r+b') as f:
        f.seek(20)
        f.write(bytes.fromhex(backbone))
    shutil.copyfile(base/'state.pt',out/'state.pt')
    meta.update(build=out.name,parent_sha256=active['bank'],backbone_sha256=backbone,sha256=digest(out/'core.bin'),
                spatial=visual,language=language,updated=0,encoder_frozen=True)
    (out/'core.json').write_text(json.dumps(meta,indent=2,allow_nan=False)+'\n')
    print(out,backbone,meta['sha256'])

if __name__=='__main__':
    assemble(*(ROOT/'runs'/arg for arg in sys.argv[1:]))
