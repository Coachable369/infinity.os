"""Authenticate the prospective panel and run the local comparison model independently."""
from qa19_eval import *
PIN20='7d308a0a5e61954ee414470ecfad41c6a1f87c367846fe72f9e9ccbb6d52661a'

# ------------------------=
# FUNC: panel20
# DESC: Separate evaluator-only annotations from runtime observations.
# ------------------=
def panel20():
    path=folder(58297)
    require(digest(path/'lock.json')==PIN20)
    cfg=read(path/'lock.json')
    rows=read(path/'items.json')
    require(seal(rows)==cfg['items'] and identities()==cfg['pins'])
    return cfg,rows

if __name__=='__main__':
    out=output()
    cfg,rows=panel20()
    require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
    start=metrics()
    raw=forward([r['prompt'] for r in rows])
    score(out,'Hermes',rows,[a-b for a,b,*_ in raw],start)
