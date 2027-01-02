"""Locked learning curves. No labels reach inference, no test predictions feed the journals."""
from archive_paths import run_file
from collections import Counter
from dataclasses import asdict
import json
import os
from pathlib import Path
import random
import resource
import secrets
import shutil
import statistics
import sys
import tempfile
import time

from dam_panel import ROOT,DEST,COUNTS,read,seal,lock,causal,structured,digest
from acf_route_check import paired
from fit_pathways import corpus
from fit_causal_paths import source
from acf.graph import Budget,canonical
from acf.tasks import parse_task
from adaptive import Adaptive,solve,proposed
from fabric_action_reader import ActionReader
from dam import Store,RIGHTS
from dam_learning import Learner,attest,observation
from dam_route import Index
from dam_causal import CHANNELS,evidence,cues,calibration,Causal
from pathways import execute,foundation
from reader_release import security_pins
from release_compat import current_pins

REF = ROOT/'runs/20261231T123234793815Z-22249'
BUDGET = Budget(activations=256,width=5)
ARMS = ('ACF','DAM','CPP','combined')


# ------------------------=
# FUNC: runtime_panel
# DESC: Bind only the journal implementation to its security patch while preserving every data and scoring pin.
# ------------------=
def runtime_panel(spec):
    return dict(spec,files_sha=current_pins(security_pins(spec['files_sha'])))


# ------------------------=
# FUNC: stream
# DESC: Sample one complete checked source trajectory per experience, independently of held-out queries.
# ------------------=
def stream(seed):
    rng = random.Random(seed)
    cases = list(corpus(seed+33,900))
    rng.shuffle(cases)
    for i,(task,paths,truth) in enumerate(cases[:10000]):
        route = paths[0] if i%2 else rng.choice(paths[1:])
        valid = all(execute(route,x)==y for x,y in (*task.examples,(task.query,truth)))
        yield proposed(task,route,valid,'trial'+str(i),'analogical' if task.domain in ('analogy','transfer') else 'procedural')


# ------------------------=
# FUNC: language
# DESC: Assign outcome credit only to non-tied comparisons on disjoint labeled training prompts.
# ------------------=
def language(reader):
    for i,(goal,y) in enumerate(list(source())[2048:]):
        values = evidence(reader,goal)
        batch = [observation('r:compare',k,goal.output,'causal',cues(goal,values),bool(v*y>0),
                           'case'+str(i)+'x'+str(j)) for j,(k,v) in enumerate(zip(CHANNELS,values)) if v]
        if batch:
            yield batch


# ------------------------=
# FUNC: guard
# DESC: Reject losses of established procedural routes or any unexpected form of factual knowledge.
# ------------------=
def guard(old,new):
    existing = {m.key for m in new if m.kind in ('causal','procedural','analogical')}
    return len(existing)==len(new) and all(m.key in existing for m in old if m.wins>=3)


# ------------------------=
# FUNC: advance
# DESC: Count cases independently from their number of decisions and limit every signed transaction.
# ------------------=
def advance(learner,key,events,n):
    batch = []
    commits = decisions = 0
    start = time.process_time()
    rev = learner.store.snapshot()[0]
    for i in range(n):
        new = next(events)
        if not new:
            raise ValueError('no observable decision')
        batch.extend(new)
        if len(batch)>248 or i==n-1:
            proof = attest(key,learner.store.user,rev,batch)
            result = learner.learn(rev,batch,proof)
            rev = result['revision']
            commits += 1
            decisions += len(batch)
            batch = []
    return dict(commits=commits,decisions=decisions,cpu_s=time.process_time()-start)


# ------------------------=
# FUNC: measure
# DESC: Measure resident inference, including retrieval and decision costs, separately from fitting and startup.
# ------------------=
def measure(fn,items):
    wall = []
    hits = []
    calls = answered = 0
    by = Counter()
    count = Counter()
    start = time.process_time_ns()
    for domain,x,y in items:
        t = time.perf_counter_ns()
        value,steps = fn(x)
        wall.append(time.perf_counter_ns()-t)
        hits.append(int(value==y))
        calls += steps
        answered += value is not None
        by[domain] += hits[-1]
        count[domain] += 1
    cpu = (time.process_time_ns()-start)/1e9
    return dict(correct=sum(hits),n=len(hits),answered=answered,faculty=dict(by),denominator=dict(count),
                cpu_s=cpu,correct_per_cpu_s=sum(hits)/cpu,p50_ms=statistics.median(wall)/1e6,
                p95_ms=sorted(wall)[int(.95*len(wall))]/1e6,activations=calls,hits=hits)


# ------------------------=
# FUNC: evaluate
# DESC: Compare identical primitives on structured trials and the real ACF action reader on text.
# ------------------=
def evaluate(engine,arm,index,head,items,text):
    use_cpp = arm in ('CPP','combined')
    active = index if arm in ('DAM','combined') else None
    engine.index = active
    engine.causal = head if use_cpp else None

    # ------------------------=
    # FUNC: reply
    # DESC: Route text without any answer labels. Keep the original baseline dispatch for the fixed control.
    # ------------------=
    def reply(x):
        goal,_ = parse_task(x)
        if arm=='ACF':
            v = engine.reader.infer(goal.output,goal.intent,*goal.options)
        else:
            values = evidence(engine,goal)
            v,_ = Causal.rank(goal,values,engine.causal,active)
            if abs(v)<=1e-8:
                v = values[0]
        return (None if not v else int(v<0)),0

    # ------------------------=
    # FUNC: reason
    # DESC: Keep all computation limits equal across ablations and preserve abstentions.
    # ------------------=
    def reason(x):
        r = solve(x,active,engine.prior if use_cpp else None,BUDGET)
        return r.value,r.stats['activations']

    result = measure(reply,items) if text else measure(reason,items)
    if text:
        prompts = [q for _,q,_ in items]
        actual = ActionReader.batch(engine,prompts) if arm=='ACF' else engine.batch(prompts)
        if [int(v*(1-2*y)>0) for v,(_,_,y) in zip(actual,items,strict=True)]!=result['hits']:
            raise ValueError('dispatch disagreement')
    return result


# ------------------------=
# FUNC: study
# DESC: Replay serialized snapshots at fixed sample counts, preserving paired outcomes and unchanged bank hashes.
# ------------------=
def study():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    if shutil.disk_usage(out).free<512*1024**2:
        raise OSError('insufficient headroom')
    spec = read(DEST/'panel.json')
    seed = spec['seed']
    if lock(seed)!=runtime_panel(spec) or digest(DEST/'panel.json')!=digest(REF/'panel.json'):
        raise ValueError('panel drift')
    reference = read(REF/'hermes.json')
    parent = read(run_file(REF, 'json'))
    if not reference['sha256']==spec['prompts']==parent['sha256'] or reference['build']!=REF.name:
        raise ValueError('reference drift')
    prompts = causal(seed)
    trials = [(t.domain,t,y) for t,y in structured(seed)]
    from versions import paths
    from acf.native import MODEL
    bank,model = paths(MODEL)
    pinned = {bank/'core.bin':MODEL['bank'],run_file(model):MODEL['model']}
    if any(digest(p)!=v for p,v in pinned.items()):
        raise ValueError('changed baseline')
    record = dict(build=out.name,lock=digest(DEST/'panel.json'),code=digest(Path(__file__)),budget=asdict(BUDGET),
                  runtime=runtime_panel(spec)['files_sha'],reference=REF.name,energy_j=None,promoted=False,curves={},human_iq=None)
    (out/'lock.json').write_bytes(canonical(record))
    engine = Adaptive()
    try:
        for text,items,events,name in [(True,prompts,language(engine),'causal'),(False,trials,stream(seed),'operators')]:
            head = calibration()
            with tempfile.TemporaryDirectory(dir=out) as directory:
                secret,key = secrets.token_bytes(32),secrets.token_bytes(32)
                table = record['curves'][name] = {}
                store = Store(directory,'study',secret,RIGHTS)
                previous = 0
                for n in COUNTS:
                    timing = advance(Learner(store,{'verified':key},guard),key,events,n-previous)
                    previous = n
                    store.close()
                    store = Store(directory,'study',secret,RIGHTS)
                    idx = Index(store)
                    current = table[n] = dict(train=timing,revision=idx.rev,retained=len(store.snapshot()[2]),
                                               storage=sum(p.stat().st_size for p in Path(directory).iterdir()))
                    for arm in ARMS:
                        current[arm] = evaluate(engine,arm,idx,head,items,text)
                    if text:
                        for who,values in [('Hermes',[a-b for a,b in reference['logits']]),('native',parent['margins'])]:
                            current[who] = dict(correct=sum(int(v*(1-2*y)>0) for (_,_,y),v in zip(items,values,strict=True)),
                                                answered=sum(int(bool(v)) for v in values))
                    current['paired'] = {arm:paired(current['combined']['hits'],current[arm]['hits']) for arm in ARMS[:-1]}
                    if n and any(current[k]['hits']!=table[0][k]['hits'] for k in ('ACF','CPP')):
                        raise ValueError('control drift')
                    print(name,n,[current[a]['correct'] for a in ARMS],current['retained'],current['storage'],flush=True)
                    (out/'partial.json').write_bytes(canonical(record))
                store.close()
                engine.index = None
    finally:
        engine.close()
    if any(digest(p)!=v for p,v in pinned.items()):
        raise ValueError('backbone changed')
    record.update(pair_unchanged=True,peak_rss_bytes=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                  max_child_rss_bytes=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)
    (out/'study.json').write_text(json.dumps(record,indent=2)+'\n')

if __name__=='__main__':
    study()
