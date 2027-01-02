"""Post-lock diagnostics. Never substitute these results for the sealed independent panel."""
from archive_paths import run_file
import re
import sys
import json
import time
import subprocess
import numpy as np
from qa14_base import output,save,read,paths,require,digest,identities,instance,ROOT
from qa16_eval import folder,seal,load,Reader,metrics
from qa14_verify import decisions
from hermes_matrix import forward


# ------------------------=
# FUNC: supplement
# DESC: Repair only the corrupted operator token in a separately named post hoc sensitivity check.
# ------------------=
def supplement(out):
    frozen = folder(46105)
    items = read(frozen/'panel.json')['novel']
    require(seal(items)==read(frozen/'lock.json')['novel'])
    revised = [(g,i,re.sub(r'\bma[a-z](?=\()','max',q),y) for g,i,q,y in items]
    fixes = [row for row,src in zip(revised,items) if row[2]!=src[2]]
    require(len(fixes)==32)
    save(out,'supplement',dict(items=fixes,seal=seal(fixes)))
    reference = forward([q for _,_,q,_ in fixes])
    model = load()
    engine = instance()
    try:
        rows = {}
        for mode in ('off','metric','symbolic','full'):
            r = Reader(engine,model,structure=mode,semantic=mode=='full')
            values = r.batch([q for _,_,q,_ in fixes])
            rows[mode] = sum(int(v*(2*y-1)>0) for v,(*_,y) in zip(values,fixes,strict=True))
        rows['Hermes'] = sum(int((a-b)*(2*y-1)>0) for (a,b,*_),(*_,y) in zip(reference,fixes,strict=True))
        print('supplement',rows,flush=True)
        save(out,'scores',rows)
        # Include the native startup cost on a systematic sample. No benchmark labels used here.
        timing = {}
        for mode in ('off','full'):
            r = Reader(engine,model,structure=mode,semantic=mode=='full')
            wall = []
            start = metrics()
            for _,_,q,_ in items[::12]:
                t = time.perf_counter_ns()
                r.batch([q])
                wall.append((time.perf_counter_ns()-t)/1e6)
            end = metrics()
            timing[mode] = dict(n=len(wall),ms=np.quantile(wall,[.5,.95]).tolist(),cpu=end[1]-start[1],rss=end[2:])
        save(out,'latency',timing)
        print('latency',timing,flush=True)
    finally:
        engine.close()


# ------------------------=
# FUNC: regression
# DESC: Validate immutable foundation digests, paired results, replay, nested CLI and the default regression gates.
# ------------------=
def regression(out,candidate,curve,experience,replay,functional,security):
    pins = identities()
    require(pins==read(folder(46105)/'lock.json')['pins'])
    registry = read()
    for v in registry['versions'].values():
        bank,model = paths(v)
        require(digest(bank/'core.bin')==v['bank'] and digest(run_file(model))==v['model'])
    new = read(folder(candidate)/'CAG.json')
    old = read(folder(45573)/'release.json')
    require(all(new[k]==old[k] for k in ('hits','scores','human','margins')))
    checks = {}
    for n in (0,10,100,1000,10000):
        a,b = [read(folder(i)/f'stage{n}.json') for i in (44642,curve)]
        require(a['hits']==b['hits'] and decisions(a)==decisions(b) and a['audit']==b['audit'])
        x,y = [read(folder(i)/f'e{n}.json') for i in (44658,experience)]
        require(all(x[k]==y[k] for k in ('metrics','labels','queries','answered')))
        c,d = [read(folder(i)/'guarded-retention.json')[str(n)] for i in (44658,experience)]
        require(c['top1']==d['top1'] and not d['other'])
        checks[n] = dict(hits=b['total'],repeat=b['replays'],retained=d['top1'])
    for k in ('mixed','historical','actions'):
        x,y = [read(folder(i)/(k+'.json')) for i in (44658,experience)]
        require(x.keys()==y.keys() and all(x[a][v]==y[a][v] for a in x for v in ('scores','margins','lookups')))
    s = read(folder(replay)/'replay.json')
    require(not s['declines'] and len(s['passed_forms'])==4 and all(s['passed_forms']))
    for i,k in [(functional,'functional'),(security,'security')]:
        tests = read(folder(i)/(k+'.json'))['tests']
        require(all(tests.values()) and len(tests)==(28 if k=='functional' else 20))
    q = 'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) c42 B) d42 Answer A or B.'
    p = dict(domain='math',cues=['scale','difference'],examples=[[[2,4],[3,7]],[[5,6],[9,11]]],query=[8,9])
    calls = [json.loads(subprocess.check_output([ROOT/'ariaes',mode,option,data],timeout=90))
             for mode,option,data in [('--promoted','--choice',q),('--adaptive','--problem',json.dumps(p))]]
    require(calls[0]['choice']==0 and calls[1]['value']==[15,17])
    save(out,'verified',dict(pins=pins,checks=checks,cli=calls,versions=list(registry['versions']),inputs=sys.argv[1:]))
    print(len(pins),len(registry['versions']),checks,flush=True)


if __name__=='__main__':
    if len(sys.argv)==1:
        supplement(output())
    else:
        regression(output(),*sys.argv[1:])
