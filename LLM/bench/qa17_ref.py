"""Lock native, M2, unassisted and local CPU reference decisions before fitting an ARD module."""
from archive_paths import run_file
from qa14_base import ROOT,read,output,save,require,instance,paths,digest,DEST,sys
from qa16_eval import folder,seal,load,Reader,metrics
from standard import probe,BIN
from hermes_matrix import forward,MODEL
from pathlib import Path

PIN = '74f50d76e9b279e6be54a43349a0db7cfbaa3d2be50070adf41fed1bd26febf1'


# ------------------------=
# FUNC: frozen
# DESC: Require the exact locked inputs and answer keys before scoring.
# ------------------=
def frozen():
    base = folder(48545)
    require(digest(base/'lock.json')==PIN)
    lock = read(base/'lock.json')
    items,groups = read(base/'items.json'),read(base/'clean.json')
    require(seal(items)==lock['items'] and seal(groups)==lock['clean'])
    return items,groups


# ------------------------=
# FUNC: score
# DESC: Count ties as failures, preserve paired decisions and keep model inputs free of labels.
# ------------------=
def score(out,key,items,values,start):
    end = metrics()
    hits = [int(v*(2*r['label']-1)>0) for r,v in zip(items,values,strict=True)]
    result = dict(hits=hits,values=values,cpu=end[1]-start[1],elapsed=end[0]-start[0],rss=end[2:],items=seal(items))
    save(out,key,result)
    print(key,sum(hits),len(hits),round(result['cpu'],2),flush=True)


if __name__=='__main__':
    out = output()
    items,_ = frozen()
    lines = [d['prompt'] for d in items]
    if 'hermes' in sys.argv:
        require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
        start = metrics()
        raw = forward(lines)
        score(out,'Hermes',items,[a-b for a,b,*_ in raw],start)
    else:
        v = read()['versions']['0.11.0']
        bank,model = paths(v)
        require(digest(bank/'core.bin')==v['bank'] and digest(run_file(model))==v['model'])
        start = metrics()
        values = probe([BIN/'assess',run_file(model),bank/'core.bin',v['bank']],'binary',lines,1)
        score(out,'native',items,values,start)
        base = instance()
        try:
            m = load()
            for key,config in [('symbolic',dict(structure='symbolic')),('M2',dict(structure='full',semantic=True,cpp=True,bridges=True))]:
                reader = Reader(base,m,**config)
                start = metrics()
                score(out,key,items,reader.batch(lines),start)
                print(reader.counts)
        finally:
            base.close()
