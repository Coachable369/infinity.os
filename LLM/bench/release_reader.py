"""Publish only a separately versioned, replayed guarded reader. Never register native weights."""
import fcntl
import json
import os
from pathlib import Path
import secrets
import tempfile

from dam_study import (ROOT,DEST,COUNTS,Store,RIGHTS,Learner,guard,advance,stream,language,
                       Adaptive,read,structured,causal)
from dam_verify import verify,require
from dam_retention import designs
from acf.graph import canonical
from acf_replica import OUT,panel
from acf_verify import RECHECK
from acf_eval import summarize
from acf_actions import split
from dam import FORMAT,PAIR
from pathways import execute
from replay12 import run
from reader_release import load,assets,digest,RELEASES,REGISTRY
from versions import semver,REGISTRY as NATIVE

VERSION = '0.12.0'


# ------------------------=
# FUNC: freeze
# DESC: Recreate the verified source streams in empty disposable namespaces and strip source IDs and secrets.
# ------------------=
def freeze(seed):
    rows = []
    engine = Adaptive()
    try:
        for cases in (language(engine),stream(seed)):
            with tempfile.TemporaryDirectory(dir=ROOT/'runs') as tmp:
                key = secrets.token_bytes(32)
                store = Store(tmp,'training',secrets.token_bytes(32),RIGHTS)
                try:
                    learner = Learner(store,{'verified':key},guard)
                    previous = 0
                    for n in COUNTS:
                        advance(learner,key,cases,n-previous)
                        previous = n
                    for m in store.snapshot()[2]:
                        require(m.origin=='verified' and not m.source and not m.contested)
                        rows.append([m.junction,m.decision,m.domain,m.kind,m.terms,m.wins,m.losses,m.cost,m.confidence])
                finally:
                    store.close()
    finally:
        engine.close()
    return canonical(dict(format=FORMAT,pair=PAIR,rows=rows))


# ------------------------=
# FUNC: programs
# DESC: Replay the exported profile against every recorded rule, multi-probe design and fresh causal comparison.
# ------------------=
def programs(engine,seed):
    baseline = read(DEST/'guard.json')
    rows = designs(seed+991)
    rules = [(task,[(task.query,truth)]) for task,truth in structured(seed)]
    result = {}
    for label,items in [('rules',rules),('replay',[next(rows) for _ in range(64)]),
                        ('reserve',[next(rows) for _ in range(128)])]:
        hits = []
        for task,hidden in items:
            d = engine.reason(task)
            hits.append(int(bool(d.path) and all(execute(d.path,x)==y for x,y in hidden)))
        require(hits==baseline[label]['guarded']['hits'] and not baseline[label]['paired']['fixed']['losses'])
        result[label] = [sum(hits),len(hits)]
    rows = causal(seed)
    choices = engine.batch([q for _,q,_ in rows])
    correct = sum(int(v*(1-2*y)>0) for v,(_,_,y) in zip(choices,rows,strict=True))
    require(correct>=max(baseline['causal']))
    result['causal'] = [correct,len(rows)]
    return result


# ------------------------=
# FUNC: assess
# DESC: Require existing four-form, ten-point, transfer, action and composition checks on the shipped instance.
# ------------------=
def assess():
    audit = verify()
    parent = read(NATIVE)
    require(parent['promoted']=='0.11.0' and audit['verified'])
    seed = read(DEST/'panel.json')['seed']
    pins = assets()
    raw = freeze(seed)
    with tempfile.TemporaryDirectory(dir=ROOT/'runs') as tmp:
        staging = Path(tmp)/'training.json'
        staging.write_bytes(raw)
        pin = digest(staging)
        engine = load(staging,pin)
        try:
            results = programs(engine,seed)
            print(results,flush=True)
            run(engine,ROOT/'reader_release.py')
            folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
            report = read(folder/'scores.json')
            baseline = read(DEST/'guarded-replay.json')
            rows = panel(read(RECHECK)['seed'])
            mixed = summarize(rows,engine.batch([q for _,q,_ in rows]))['scores']
            actions = sum(split(read(OUT/'action-lock.json')['seed'])[1],[])
            scores = summarize(actions,engine.batch([q for _,q,_ in actions]))['scores']['total']
            transfer = {k:r['candidate'] for k,r in report['transfer'].items()}
            require(mixed==baseline['mixed'] and scores==baseline['actions'] and transfer==baseline['transfer'])
            require(len(report['forms'])==4 and all(f['gate']['passed'] and f['gate']['improved']
                    and not f['gate']['regressions'] for f in report['forms']))
            indices = [{k:f['after'][k]['human']['scores']['total']['norm_score']
                        for k in ('unassisted','assisted','augmented')} for f in report['forms']]
            require(indices==baseline['forms'] and pins==assets() and parent==read(NATIVE))
            manifest = dict(version=VERSION,base=parent['promoted'],pair=list(PAIR),assets=pins,
                            profile=pin,rows=len(read(staging)['rows']),build=folder.name,passed=True,
                            replay=digest(folder/'scores.json'),controls=digest(DEST/'guarded-replay.json'),
                            indices=indices,programs=results,mixed=mixed,actions=scores,transfer=transfer,
                            native_registry=digest(NATIVE),human_iq=None)
            (folder/'training.json').write_bytes(raw)
            (folder/'release.json').write_bytes(canonical(manifest)+b'\n')
            return folder
        finally:
            engine.close()


# ------------------------=
# FUNC: publish
# DESC: Install immutable training data and evidence before atomically switching only the reader pointer.
# ------------------=
def publish(folder):
    with (ROOT/'runs/.promotion.lock').open('a') as mutex:
        fcntl.flock(mutex,fcntl.LOCK_EX)
        data = read(REGISTRY) if REGISTRY.exists() else dict(promoted=None,versions={})
        proof = read(folder/'release.json')
        require(proof['passed'] and proof['version']==VERSION and proof['native_registry']==digest(NATIVE))
        require(proof['replay']==digest(folder/'scores.json') and proof['profile']==digest(folder/'training.json'))
        require(proof['assets']==assets() and VERSION not in data['versions'])
        require(not data['promoted'] or semver(VERSION)>semver(data['promoted']))
        RELEASES.mkdir(exist_ok=True)
        target = RELEASES/VERSION
        with tempfile.TemporaryDirectory(dir=RELEASES) as temp:
            for name in ('training.json','release.json'):
                (Path(temp)/name).write_bytes((folder/name).read_bytes())
            os.rename(temp,target)
        data['versions'][VERSION] = dict(sha256=digest(target/'release.json'),base=proof['base'])
        data['promoted'] = VERSION
        tmp = REGISTRY.with_suffix('.tmp')
        tmp.write_bytes(canonical(data)+b'\n')
        os.replace(tmp,REGISTRY)
        print(target,proof['indices'][0])

if __name__=='__main__':
    publish(assess())
