"""Exercise real language learning, historical mixed panels and native specialist activation."""
import secrets
from unittest.mock import patch
from qa14_base import ROOT,read,output,save,require,instance,time,DEST,identities
from qa14_battery import SEED,metrics
from dam_study import language,advance,guard,Index,Store,Learner,RIGHTS,COUNTS
from dam_retention import retention
from dam_panel import causal,normalized
from dam_causal import Causal,evidence
from adaptive import Adaptive
from acf.tasks import parse_task,decide_text
from acf.engine import MODES
from acf_replica import panel,identity,OUT
from acf_actions import split
from acf_verify import RECHECK
from acf_eval import summarize
from fabric_action_reader import ActionReader
from standard import seal


# ------------------------=
# FUNC: fresh
# DESC: Reserve disjoint causal slices before opening the learner, excluding earlier training and validation premises.
# ------------------=
def fresh():
    used = set()
    for seed in (read(DEST/'panel.json')['seed'],SEED):
        used.update(normalized(parse_task(q)[0].intent) for _,q,_ in causal(seed))
    selected = {(k,y):[] for k in ('cause','effect') for y in (0,1)}
    for offset in range(12):
        for k,q,y in causal(SEED+10+offset):
            key = normalized(parse_task(q)[0].intent)
            if key not in used and len(selected[k,y])<60:
                selected[k,y].append((k,q,y))
                used.add(key)
        if min(map(len,selected.values()))>=60:
            break
    size = min(map(len,selected.values()))//len(COUNTS)
    require(size>0)
    result = [sum([pool[i*size:(i+1)*size] for pool in selected.values()],[]) for i in range(len(COUNTS))]
    require(len({q for part in result for _,q,_ in part})==size*4*len(COUNTS))
    return result


# ------------------------=
# FUNC: run
# DESC: Evaluate new labels only in the scorer, measuring actual decision changes and alternate routing costs.
# ------------------=
def run(out):
    sheets = fresh()
    spec = read(RECHECK)
    mixed = panel(spec['seed'])
    require(identity(spec['seed'],mixed)==spec)
    actions = read(OUT/'action-lock.json')
    parts = split(actions['seed'])[1]
    require(list(map(seal,parts))==actions['panels'])
    save(out,'lock',dict(mixed=seal(mixed),actions=actions['panels'],fresh=seal(sheets),n=list(map(len,sheets))))
    e = instance()
    db = Store(out/'events','eval',secrets.token_bytes(32),RIGHTS)
    key = secrets.token_bytes(32)
    learner = Learner(db,{'verified':key},guard)
    source = language(e)
    prev = 0
    start = metrics()
    try:
        original = e.index
        for n,rows in zip(COUNTS,sheets,strict=True):
            cost = advance(learner,key,source,n-prev)
            prev = n
            e.index = Index(db)
            qs = [q for _,q,_ in rows]
            goals = [parse_task(q)[0] for q in qs]
            fixtures = [evidence(e,g) for g in goals]
            signatures = {}
            for arm in ('context','projected','cpp','DAM','all'):
                margins = []
                for g,v in zip(goals,fixtures):
                    if arm=='projected':
                        margins.append(v[1])
                    else:
                        margins.append(Causal.rank(g,v,e.causal if arm in ('cpp','all') else None,
                                                  e.index if arm in ('DAM','all') else None)[0])
                signatures[arm] = summarize(rows,margins)
            base = ActionReader.batch(e,qs)
            signatures['ACF'] = summarize(rows,base)
            with patch.object(e.index,'query',wraps=e.index.query) as spy:
                guarded = e.batch(qs)
                lookups = spy.call_count
            signatures['guarded'] = summarize(rows,guarded)
            signatures['ungated'] = summarize(rows,Adaptive.batch(e,qs))
            require(all(a==b or not a for a,b in zip(base,guarded,strict=True)))
            summary = {k:v['scores']['total']['correct'] for k,v in signatures.items()}
            print(n,len(rows),summary,lookups,flush=True)
            save(out,'e'+str(n),dict(metrics=signatures,training=cost,queries=lookups,records=len(db.snapshot()[2]),
                answered=[int(v!=0) for v in guarded],labels=[y for _,_,y in rows]))
        private = e.index
        for key,rows in [('mixed',mixed),('actions',sum(parts,[])),('historical',causal(read(DEST/'panel.json')['seed']))]:
            qs = [q for _,q,_ in rows]
            results = {}
            for arm in ('ACF','frozen','personal','ungated'):
                e.index = original if arm=='frozen' else private
                t = time.monotonic()
                with patch.object(e.index,'query',wraps=e.index.query) as spy:
                    v = (ActionReader.batch(e,qs) if arm=='ACF' else Adaptive.batch(e,qs) if arm=='ungated' else e.batch(qs))
                    results[arm] = dict(summarize(rows,v),lookups=spy.call_count,elapsed=time.monotonic()-t)
            print(key,{k:v['scores']['total'] for k,v in results.items()},flush=True)
            save(out,key,results)
        for mode in (*MODES,'frozen'):
            e.index = original
            values,counts = [],[]
            t = metrics()
            for _,q,y in mixed:
                g,ctx = parse_task(q)
                with patch.object(e.native,'apply',wraps=e.native.apply) as calls:
                    result = e.activate(g,ctx) if mode=='frozen' else decide_text(e.fabric,q,mode)
                    s = result.stats
                    counts.append([s[k] for k in ('wall_ms','active_specialists','cycles','depth','bridges','activations')]+[calls.call_count])
                values.append(0 if result.index is None else 1-2*result.index)
            save(out,'graph-'+mode,dict(summarize(mixed,values),stats=counts,wall=time.monotonic()-t[0]))
        save(out,'guarded-retention',retention(out/'pressure'))
    finally:
        db.close()
        e.close()
    end = metrics()
    save(out,'end',dict(cpu=end[1]-start[1],rss=end[2:],pins=identities()))


if __name__=='__main__':
    folder = output()
    for name in ('events','pressure'):
        (folder/name).mkdir(mode=0o700)
    run(folder)
