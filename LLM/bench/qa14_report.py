"""Join only locally retained QA runs. Compare paired predictions, never write a registry or candidate."""
from qa14_base import ROOT,save,output,read,require,identities,sys,digest
from qa14_statistics import delta,holm,wilson
from qa14_extra import choices
import numpy as np


# ------------------------=
# FUNC: add_panel
# DESC: Recompute point estimates and paired deltas, keeping duplicate forms descriptive only.
# ------------------=
def add_panel(folder,label,groups,reference,keys):
    data = read(folder/(label+'.json'))
    hits = np.asarray(data['hits'])
    require(len(groups)==len(hits) and all(v in (0,1) for v in hits))
    effects = {}
    for group in sorted(set(groups)):
        select = np.array(groups)==group
        a,b,c = data['scores'][group]
        require(a==sum(hits[select]) and b==sum(select) and a<=c<=b)
        effects[group] = dict(delta(np.asarray(reference)[select],hits[select]),ci=wilson(a,b))
    keys[label] = dict(total=int(hits.sum()),changes=delta(reference,hits),faculty=data['scores'],effects=holm(effects))


# ------------------------=
# FUNC: multiple
# DESC: Regrade anonymous IDs and disallow missing or extra responses.
# ------------------=
def multiple(folder,label,rows):
    totals = {}
    data = read(folder/('multi-'+label+'.json'))
    for (g,_,opts,key),vote in zip(rows,data['decisions'],strict=True):
        require(0<=key<len(opts) and -1<=vote<len(opts))
        score = totals.setdefault(g,[0,0,0])
        score[0] += int(vote==key)
        score[1] += 1
        score[2] += int(vote!=-1)
    require(data['scores']==totals)
    return totals


# ------------------------=
# FUNC: aggregate
# DESC: Record exact suite coverage separately from completed and correct numerical turns.
# ------------------=
def aggregate(source):
    pre,native,reader,hermes,learn,follow,base,arch,curves = source
    spec = read(pre/'lock.json')
    require(all(read(path/'lock.json')==spec for path in (native,reader,hermes)))
    release = read(reader/'release.json')['hits']
    primary = read(base/'summary.json')
    q,d = choices()
    from standard import seal
    require(spec['four']==seal(q) and spec['delayed']==seal(d))
    compare,wide,chat = {},{},{}
    for place,names in [(reader,['ACF','release','previous']),(native,read()['versions']),(hermes,['Hermes'])]:
        for name in names:
            add_panel(place,name,spec['names'],release,compare)
            if place==reader:
                continue
            wide[name] = multiple(place,name,q+d)
            parts = {}
            for kind in ('fresh','horizon','paired','scenarios','transfer','faculties'):
                part = read(place/(name+'-'+kind+'.json'))
                m = part['metrics']
                require(len(part['rows'])==m['turns']==m['abstained']+m['completed']+m['truncated'])
                parts[kind] = m
            chat[name] = parts
    hits = {}
    for n in (0,10,100,1000,10000):
        wave = read(learn/f'e{n}.json')
        for mode,stats in wave['metrics'].items():
            values = [int(v*(1-2*y)>0) for y,v in zip(wave['labels'],stats['margins'],strict=True)]
            require(sum(values)==stats['scores']['total']['correct'])
            hits.setdefault(mode,[]).extend(values)
    causal = holm({k:delta(v,hits['ACF']) for k,v in hits.items() if k!='ACF'})
    for k,v in hits.items():
        if k in causal:
            causal[k].update(correct=sum(v),ci=wilson(sum(v),len(v)))
    causal['ACF'] = dict(correct=sum(hits['ACF']),ci=wilson(sum(hits['ACF']),len(hits['ACF'])))
    integrity = identities()
    require(integrity==primary['pins']==read(arch/'architecture.json')['identities']==read(learn/'end.json')['pins'])
    if (follow/'final.json').exists():
        require(integrity==read(follow/'final.json')['pins'])
    graph = {}
    for path in learn.glob('graph-*.json'):
        values = read(path)
        a = np.asarray(values['stats'])
        graph[path.stem] = dict(summary=values['scores']['total'],ms=np.quantile(a[:,0],[.5,.95]).tolist(),
                                mean=a.mean(axis=0).tolist(),maximum=a.max(axis=0).tolist())
    changes = {}
    for n in (0,10,100,1000,10000):
        stage = read(curves/f'stage{n}.json')
        for arm in ('full','DAM','CPP','release','wide','fixed','random','central'):
            require(sum(stage['hits'][arm])==primary['curve'][str(n)]['arms'][arm]['correct'])
        diff = {}
        for typ,ids in [('matched',[0,1]),('unseen',[2,3])]:
            values = {arm:[v for i,v in enumerate(a) if i%4 in ids] for arm,a in stage['hits'].items()}
            diff[typ] = holm({k:delta(values['full'],v,2) for k,v in values.items() if k!='full'})
        changes[n] = diff
    return dict(extra=compare,multi=wide,chat=chat,causal=causal,graph=graph,segmented=changes,pins=integrity)


if __name__=='__main__':
    folder = output()
    paths = [ROOT/'runs'/item for item in sys.argv[1:]]
    report = aggregate(paths)
    report['sources'] = {p.name:{a.name:digest(a) for a in p.glob('*.json')} for p in paths}
    save(folder,'supplement',report)
