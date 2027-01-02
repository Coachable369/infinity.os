"""Pinned pre-fit controls. No training module imports this file."""
from archive_paths import run_file
import re
import struct
import sys
from collections import Counter
from qa17_ref import *
from qa17_eval import Discovery,trained,bridge,nearest,literal
from qa14_base import identities
from qa14_battery import hard

LOCK='3cf5923459c140ec66451829cde1556fe8d164c2a9c04f41fee94d53617781c5'

# ------------------------=
# FUNC: locked
# DESC: Fail closed on changed prompts, scoring labels or configuration.
# ------------------=
def locked():
    d=folder(52918)
    require(digest(d/'lock.json')==LOCK)
    rows=read(d/'items.json')
    require(seal(rows)==read(d/'lock.json')['items'])
    return rows

# ------------------------=
# FUNC: inspect_model
# DESC: Count vocabulary loss under each embedded native vocabulary before continuation routing.
# ------------------=
def inspect_model(raw,lines):
    result=[]
    for m in re.finditer(b'ORBIT01\x00',raw):
        n,w,h,l,t,side=struct.unpack_from('<6I',raw,m.start()+8)
        pos=m.start()+32
        vocab=set()
        for i in range(n):
            size=raw[pos]
            if i>=6:
                vocab.add(raw[pos+1:pos+1+size].decode('ascii'))
            pos+=size+1
        missed=[]
        for q in lines:
            parts=re.findall('[a-z]+|[^a-z?!.,\\s]',q.lower())
            missed.append([len(parts),sum(x not in vocab for x in parts),len(set(parts)-vocab),len(q.encode())])
        result.append(dict(config=[n,w,h,l,t,side],unknown=sum(r[1] for r in missed),
                      tokens=sum(r[0] for r in missed),multi=sum(r[2]>1 for r in missed),
                      long=sum(r[0]>109 or r[3]>512 for r in missed)))
    return result

# ------------------------=
# FUNC: previous
# DESC: Use the prior opt-in discovery reader with its existing representation and composition heads.
# ------------------=
def previous(base):
    return Discovery(Reader(base,load(),structure='full',semantic=True,cpp=True,bridges=True),
                     trained(folder(48914)/'projection.bin'),composition=bridge(folder(48978)/'bridge.bin'))

# ------------------------=
# FUNC: controls
# DESC: Run prior components with only the prose supplied to the system.
# ------------------=
def controls(out):
    rows=locked()
    require(identities()==read(folder(52918)/'lock.json')['pins'])
    lines=[r['prompt'] for r in rows]
    spec=read()['versions']['0.11.0']
    bank,m=paths(spec)
    raw=(run_file(m)).read_bytes()
    hardlines=[q for _,q,_ in hard()]
    config={k:inspect_model(raw,texts) for k,texts in [('new',lines),('hard',hardlines)]}
    require(config['hard'] and all(r['config'][1:5]==[128,4,3,112] for r in config['hard']))
    print(config)
    save(out,'architecture',config)
    base=instance()
    try:
        start=metrics()
        score(out,'native',rows,probe([BIN/'assess',run_file(m),bank/'core.bin',spec['bank']],'binary',lines,1),start)
        for name,reader in [('M3',previous(base)),('literal',Discovery(base,literal)),('overlap',Discovery(base,nearest))]:
            start=metrics()
            v=reader.batch(lines) if name=='M3' else [reader.examine(q)[2] for q in lines]
            score(out,name,rows,v,start)
        r=previous(base)
        margins=r.batch(hardlines)
        audit=Counter()
        for (g,q,y),v in zip(hard(),margins):
            audit[g]+=int(v!=0)
        save(out,'coverage',dict(answers=audit,correct=sum(int(v*(2*y-1)>0) for v,(_,_,y) in zip(margins,hard()))))
        print(audit)
    finally:
        base.close()

if __name__=='__main__':
    out=output()
    if 'hermes' in sys.argv:
        require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
        items=locked()
        start=metrics()
        scores=forward([r['prompt'] for r in items])
        score(out,'Hermes',items,[a-b for a,b,*_ in scores],start)
    else:
        controls(out)
