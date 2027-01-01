"""Frozen Milestone 2 behavioral comparison. Write only new, private research runs."""
import time
import numpy as np
from qa16_panel import lexical,ROOT,read,output,save,digest,require,identities,instance,questions,seal,extra
from qa14_battery import checkpoint,metrics
from qa14_statistics import delta,wilson,holm
from cag_model import load
from cag_route import GroundedIndex,Reader


# ------------------------=
# FUNC: folder
# DESC: Resolve a single archived build ID without modifying its contents.
# ------------------=
def folder(suffix):
    path, = (ROOT/'runs').glob('*-'+str(suffix))
    return path


# ------------------------=
# FUNC: measure
# DESC: Measure fixed batches including native startup and retain per-batch amortized timings.
# ------------------=
def measure(reader,items):
    lat,values = [],[]
    start = metrics()
    for pos in range(0,len(items),96):
        batch = [q for _,_,q,_ in items[pos:pos+96]]
        t = time.perf_counter_ns()
        values.extend(reader.batch(batch))
        lat.append((time.perf_counter_ns()-t)*1e-6/len(batch))
    stop = metrics()
    hits = [int(v*(2*y-1)>0) for v,(*_,y) in zip(values,items,strict=True)]
    return dict(hits=hits,margins=values,cpu=stop[1]-start[1],rss=stop[2:],
                latency=np.quantile(lat,[.5,.95]).tolist(),votes=reader.counts.copy())


# ------------------------=
# FUNC: evaluate
# DESC: Keep per-item results, controls and matched Hermes evidence distinct from training diagnostics.
# ------------------=
def evaluate(out):
    frozen = folder(46105)
    require(digest(frozen/'lock.json')=='8d885ade894ce1317e1787e37dc98c89e64d322077bf962870fb5584eaf49770')
    lock = read(frozen/'lock.json')
    panel = read(frozen/'panel.json')
    require(all(seal(rows)==lock[key] for key,rows in panel.items()) and identities()==lock['pins'])
    require(read(folder(46154)/'hermes.json')['seal']==lock['novel'])
    require(read(folder(30190)/'lock.json')['binary']==seal(extra()))
    require(read(folder(27746)/'lock.json')==read(folder(45573)/'lock.json'))
    engine = instance()
    try:
        init = metrics()
        model = load()
        ready = metrics()
        save(out,'load',dict(start=init,finish=ready))
        for mode in ('dictionary','ranked','strict','full'):
            data = lexical(out,lambda db:GroundedIndex(db,model,mode))
            save(out,'lex-'+mode,data)
            print(mode,[(sum(x['hits']),sum(x['other']),sum(x['empty'])) for x in data.values()],flush=True)
        configs = dict(surface={},semantic=dict(semantic=True),metric=dict(structure='metric'),
                       symbolic=dict(structure='symbolic'),full=dict(structure='full',semantic=True,cpp=True,bridges=True))
        for mode,settings in configs.items():
            reader = Reader(engine,model,**settings)
            for key,items in panel.items():
                result = measure(reader,items)
                save(out,mode+'-'+key,result)
                print(mode,key,sum(result['hits']),result['latency'],flush=True)
                if mode=='surface':
                    require(result['hits']==read(frozen/(key+'.json'))['hits'])
        battery = questions(out)
        rows,human,*_ = battery
        unique = list(dict.fromkeys(human+[q for _,q,_ in rows]))
        require(seal(rows)==lock['history'] and seal(unique)==read(folder(45573)/'lock.json')['questions'])
        start = metrics()
        values = reader.batch(unique)
        checkpoint(out,'CAG',unique,battery,values,start)
        save(out,'activation',reader.counts)
        old = read(folder(45573)/'release.json')
        new = read(out/'CAG.json')
        require(all(new[k]==old[k] for k in ('scores','human','margins','hits')))
        require(read(out/'full-selected.json')['hits']==read(frozen/'selected.json')['hits'])
    finally:
        engine.close()


# ------------------------=
# FUNC: analyze
# DESC: Pair both lexical directions, cluster related stimuli and control multiplicity across primary tests.
# ------------------=
def analyze(out):
    old = folder(46105)
    results,comparisons = {},{}
    for mode in ('surface','dictionary','full'):
        data = read(old/'lexical.json' if mode=='surface' else out/('lex-'+mode+'.json'))
        syn,opp = data['SYNONYMS'],data['ANTONYMS']
        correct = sum(syn['hits'])
        count = sum(len(row['hits'])-sum(row['empty']) for row in data.values())
        results[mode] = dict(tp=correct,predicted=count,precision=wilson(correct,count),
            recall=wilson(correct,len(syn['hits'])),errors=count-correct,opposite=len(opp['hits'])-sum(opp['hits']))
        values = np.array(syn['hits']).reshape(2,-1).T.flatten()
        if mode=='surface':
            control = values
        else:
            comparisons['recall-'+mode] = delta(values,control,2)
            if mode=='dictionary':
                lookup = values
            else:
                comparisons['incremental'] = delta(values,lookup,2)
    for key,items in read(old/'panel.json').items():
        for group in sorted(set(r[0] for r in items)):
            ids = [i for i,r in enumerate(items) if r[0]==group]
            scores = {}
            for mode in ('surface','semantic','metric','symbolic','full','Hermes'):
                if mode=='Hermes':
                    if key=='selected':
                        scores[mode] = read(folder(30190)/'Hermes.json')['scores'][group][0]
                        continue
                    data = read(folder(46154)/'hermes.json')
                else:
                    data = read(out/(mode+'-'+key+'.json'))
                hits = [data['hits'][i] for i in ids]
                scores[mode] = sum(hits)
                if mode=='surface':
                    baseline = hits
                if mode=='full':
                    comparisons[group] = delta(hits,baseline,len(ids)//12 if key=='novel' else 1)
                    scores['ci'] = wilson(sum(hits),len(ids))
            results[group] = dict(n=len(ids),**scores)
    save(out,'summary',dict(results=results,tests=holm(comparisons)))
    print(results)


if __name__=='__main__':
    out = output()
    evaluate(out)
    analyze(out)
