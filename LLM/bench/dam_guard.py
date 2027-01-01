"""Matched activations, two fixed baselines, separate replay and prospectively sealed synthesis."""
from dataclasses import asdict,replace
import json
import os
from pathlib import Path
import secrets
import tempfile

from dam_study import (ROOT,DEST,Index,Learner,Store,RIGHTS,guard,stream,advance,language,
                       paired,measure,lock,causal,structured,read,digest,COUNTS,runtime_panel)
from dam_retention import designs
from acf.graph import canonical
from guarded import Guarded,recover,LIMITS
from adaptive import solve
from pathways import execute,foundation
from fabric_action_reader import ActionReader


# ------------------------=
# FUNC: compare
# DESC: Score exact withheld queries and multi-probe designs, retaining abstentions and both pass costs.
# ------------------=
def compare(items,index,prior):
    report = {}
    for arm in ('fixed','wide','guarded'):
        # ------------------------=
        # FUNC: infer
        # DESC: Apply the same primitive, depth, time and activation limits without seeing any query labels.
        # ------------------=
        def infer(task):
            if arm=='guarded':
                return recover(task,index,prior,LIMITS)
            return solve(task,None,None,replace(LIMITS,width=11) if arm=='wide' else LIMITS)

        # ------------------------=
        # FUNC: evaluate
        # DESC: Execute a chosen route on every additional probe after inference.
        # ------------------=
        def evaluate(data):
            task,probes = data
            d = infer(task)
            if d.stats['activations']>LIMITS.activations or d.stats['reserved']>LIMITS.memory:
                raise ValueError('over budget')
            value = tuple(execute(d.path,x) for x in probes) if d.value is not None else None
            return value,d.stats['activations']

        report[arm] = measure(evaluate,items)
    report['paired'] = {k:paired(report['guarded']['hits'],report[k]['hits']) for k in ('fixed','wide')}
    return report


# ------------------------=
# FUNC: design_items
# DESC: Keep hidden constraints outside the task object supplied to the search.
# ------------------=
def design_items(rows):
    return [('synthesis',(task,tuple(x for x,y in extra)),tuple(y for x,y in extra)) for task,extra in rows]


# ------------------------=
# FUNC: run
# DESC: Freeze the follow-up and evaluate conservative recovery against narrow and wider fixed beams.
# ------------------=
def run():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    panel = read(DEST/'panel.json')
    seed = panel['seed']
    if runtime_panel(panel)!=lock(seed):
        raise ValueError('panel mismatch')
    original = designs(seed+991)
    known = [next(original) for _ in range(64)]
    # Remove earlier program identities, including aliases on the original witness set.
    seen = set()
    for task,extra in known:
        seen.add(tuple(y for x,y in task.examples+extra))
    new = []
    for task,extra in original:
        key = tuple(y for x,y in task.examples+extra)
        if key in seen:
            raise ValueError('duplicate design')
        seen.add(key)
        new.append((task,extra))
        if len(new)==128:
            break
    if len(new)!=128:
        raise ValueError('incomplete reserve')
    report = dict(build=out.name,code=digest(Path(__file__)),policy=digest(ROOT/'guarded.py'),
                  budget=asdict(LIMITS),original=digest(DEST/'panel.json'),promoted=False,
                  runtime=runtime_panel(panel)['files_sha'],reserve=digest_rows(new),replayed=digest_rows(known))
    (out/'lock.json').write_bytes(canonical(report))
    key = secrets.token_bytes(32)
    with tempfile.TemporaryDirectory(dir=out) as temp:
        store = Store(temp,'programs',secrets.token_bytes(32),RIGHTS)
        try:
            learner = Learner(store,{'verified':key},guard)
            events = stream(seed)
            previous = 0
            for n in COUNTS:
                advance(learner,key,events,n-previous)
                previous = n
            idx = Index(store)
            prior = foundation()
            for k,items in [('rules',[(t.domain,(t,(t.query,)),(y,)) for t,y in structured(seed)]),
                            ('replay',design_items(known)),('reserve',design_items(new))]:
                report[k] = compare(items,idx,prior)
                print(k,[report[k][a]['correct'] for a in ('fixed','wide','guarded')],report[k]['paired'])
        finally:
            store.close()
        engine = Guarded()
        store = Store(temp,'events',secrets.token_bytes(32),RIGHTS)
        try:
            events = language(engine)
            previous = 0
            for n in COUNTS:
                advance(Learner(store,{'verified':key},guard),key,events,n-previous)
                previous = n
            engine.index = Index(store)
            rows = causal(seed)
            prompts = [q for _,q,_ in rows]
            control = ActionReader.batch(engine,prompts)
            guarded = engine.batch(prompts)
            if any(u and u!=v for u,v in zip(control,guarded,strict=True)):
                raise ValueError('unsupported overwrite')
            report['causal'] = [sum(int(v*(1-2*y)>0) for v,(_,q,y) in zip(arm,rows,strict=True))
                                for arm in (control,guarded)]
        finally:
            engine.close()
            store.close()
    (out/'guard.json').write_text(json.dumps(report,indent=2)+'\n')
    print(out,report['causal'])
    if any(report[k]['paired']['fixed']['losses'] for k in ('rules','replay','reserve')):
        raise SystemExit(1)


# ------------------------=
# FUNC: digest_rows
# DESC: Seal prompts and held-out constraints before fitting any profile.
# ------------------=
def digest_rows(rows):
    import hashlib
    return hashlib.sha256(canonical([(vars(t),extra) for t,extra in rows])).hexdigest()

if __name__=='__main__':
    run()
