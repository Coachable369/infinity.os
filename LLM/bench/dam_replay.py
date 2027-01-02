"""Run the existing historical gates, plus unchanged ACF and action-reader controls at 10k experience."""
import argparse
import json
import os
import secrets
import tempfile
from pathlib import Path
from dam_study import (ROOT,DEST,Adaptive,Store,RIGHTS,Learner,guard,advance,language,Index,
                       digest,read,causal,solve,COUNTS,REF)
from acf_replica import OUT,panel,identity
from acf_verify import RECHECK
from acf_eval import summarize
from acf_actions import split
from replay12 import run
from versions import REGISTRY

from release_compat import current_panel

# ------------------------=
# FUNC: replay
# DESC: Compare every historical control in a disposable profile and record any decline without promotion.
# ------------------=
def replay(guarded=False):
    spec = read(RECHECK)
    rows = panel(spec['seed'])
    if identity(spec['seed'],rows)!=current_panel(spec):
        raise ValueError('ACF control changed')
    old = read(OUT/'action-gate.json')
    from guarded import Guarded
    engine = Guarded() if guarded else Adaptive()
    registry = digest(REGISTRY)
    path = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    try:
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as temp:
            key = secrets.token_bytes(32)
            store = Store(temp,'audit',secrets.token_bytes(32),RIGHTS)
            try:
                learner = Learner(store,{'verified':key},guard)
                events = language(engine)
                prev = 0
                for n in COUNTS:
                    advance(learner,key,events,n-prev)
                    prev = n
                engine.index = Index(store)
                run(engine,ROOT/('guarded.py' if guarded else 'adaptive.py'))
                report = read(path/'scores.json')
                mixed = summarize(rows,engine.batch([q for _,q,_ in rows]))['scores']
                actions = sum(split(read(OUT/'action-lock.json')['seed'])[1],[])
                scores = summarize(actions,engine.batch([q for _,q,_ in actions]))['scores']['total']
                declines = []
                for family,current,prior in [('mixed',mixed,old['scores']),
                                              ('transfer',{k:r['candidate'] for k,r in report['transfer'].items()},old['transfer'])]:
                    for group,vals in prior.items():
                        for k in ('correct','answered'):
                            if current[group][k]<vals[k]:
                                declines.append([family,group,k,current[group][k],vals[k]])
                if scores['correct']<old['integrated']['all']['correct']['actions'] or scores['answered']<old['integrated']['all']['coverage']['actions']:
                    declines.append(['actions'])
                if digest(REGISTRY)!=registry:
                    raise ValueError('unexpected release change')
                result = dict(build=path.name,registry=registry,reader=report['reader'],forms=[
                    {k:f['after'][k]['human']['scores']['total']['norm_score'] for k in ('unassisted','assisted','augmented')}
                    for f in report['forms']],passed_forms=[f['gate']['passed'] for f in report['forms']],
                    transfer={k:r['candidate'] for k,r in report['transfer'].items()},declines=declines,
                    actions=scores,mixed=mixed,prior=digest(OUT/'action-gate.json'),scores=digest(path/'scores.json'),
                    eligible=False,promoted=False,human_iq=None)
                (path/'replay.json').write_text(json.dumps(result,indent=2)+'\n')
                print(result['forms'][0],declines,scores,mixed['total'])
                if declines or not all(result['passed_forms']):
                    raise SystemExit(1)
            finally:
                store.close()
    finally:
        engine.close()

if __name__=='__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--guarded',action='store_true')
    replay(parser.parse_args().guarded)
