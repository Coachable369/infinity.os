"""Recompute research acceptance from raw actions. This command cannot publish a model."""
import json
import os
from acf_replica import panel,identity,LOCK,OUT,read,digest,ROOT
from acf_verify import RECHECK
from acf_eval import summarize,MODES
from acf_route_check import paired
from simverb import PARENT,seal
from versions import index_gain
from replay12 import check_transfer
from depth import validate_depth

from release_compat import current_panel

# ------------------------=
# FUNC: verify
# DESC: Validate independent evidence layers, count ties as misses and reject per-domain losses.
# ------------------=
def verify():
    lock = read(RECHECK)
    rows = panel(lock['seed'])
    if identity(lock['seed'],rows)!=current_panel(lock):
        raise ValueError('unverified inference surface')
    report = read(OUT/'replicated.json')
    if (report['lock']!=digest(LOCK) or read(LOCK)['keys']!=lock['keys'] or
            set(report['arms'])!=set(MODES)|{'integrated','Hermes','0.11.0','context12','overlap_bfs'}):
        raise ValueError('incomplete ablation')
    counts = {}
    for name,arm in report['arms'].items():
        if summarize(rows,arm['margins'])['scores']!=arm['scores']:
            raise ValueError('score mismatch')
        counts[name]=[int(value*(1-2*y)>0) for (_,_,y),value in zip(rows,arm['margins'],strict=True)]
    if report['regressions']:
        raise ValueError('declined')
    for ref in ('0.11.0','context12'):
        for domain,v in report['arms'][ref]['scores'].items():
            for metric in ('correct','answered'):
                if report['arms']['integrated']['scores'][domain][metric]<v[metric]:
                    raise ValueError('regression')
    history = read(OUT/'history-recheck.json')
    scores = read(OUT/'scores.json')
    if (history['report']!=digest(OUT/'scores.json') or history['lock']!=digest(RECHECK)
            or len(scores['forms'])!=4 or len({r['form'] for r in scores['forms']})!=4
            or not all(r['gate']['passed'] and r['gate']['improved'] for r in scores['forms'])):
        raise ValueError('missing history')
    check_transfer(scores['transfer'])
    index_gain(PARENT,scores,'0.11.0')
    validate_depth(scores)
    if any(read(OUT/(name+'.json'))['passed'] is not True for name in ('retention','transfer','alignment')):
        raise ValueError('experience checks')
    routing = read(OUT/'route-replica.json')
    if routing['policy']!=digest(OUT/'route.json') or read(OUT/'route.json')['weights']!=seal(read(OUT/'weights/policy.json')):
        raise ValueError('policy drift')
    for k,v in routing['outcomes'].items():
        if len(v)!=routing['n'] or any(x not in (0,1) for x in v) or sum(v)!=routing['correct'][k]:
            raise ValueError('invalid outcomes')
        if k!='learned' and routing['paired'][k]!=paired(routing['outcomes']['learned'],v):
            raise ValueError('paired outcomes changed')
    arms = routing['correct']
    replicated = arms['learned']>max(v for k,v in arms.items() if k!='learned')
    comparisons = {}
    for k in ('Hermes','context12','full','goal','overlap_bfs'):
        comparisons[k] = {}
        for label,groups in [('all',set(g for g,_,_ in rows)),('language',{'piqa','ecare-validation','analogy','functional_transfer'}),
                             ('commonsense',{'piqa','ecare-validation'}),('symbolic',{'composition','horizon','detour'})]:
            ix = [i for i,(g,q,y) in enumerate(rows) if g in groups]
            a,b = [[counts[arm][i] for i in ix] for arm in ('integrated',k)]
            comparisons[k][label] = dict(n=len(ix),candidate=sum(a),control=sum(b),**paired(a,b))
    return dict(build=os.environ['INFINITY_BUILD_ID'],experimental=True,passed_research_replay=True,
                replicated_neural_advantage=replicated,eligible_for_promotion=False,promoted=False,
                index=history['forms'][0]['index'],human_iq=None,comparisons=comparisons)

if __name__=='__main__':
    result = verify()
    folder = ROOT/'runs'/result['build']
    folder.mkdir()
    print(result['comparisons']['Hermes'],flush=True)
    (folder/'gate.json').write_text(json.dumps(result,indent=2)+'\n')
