"""Compare independently frozen CPU decisions. No writes to any released checkpoint or user profile."""
from archive_paths import run_file
from collections import Counter
from dataclasses import asdict
import json
import os
import resource
import statistics
import sys
import time

from acf_lock import ROOT,OUT,LOCK,read,digest,panel,identity
from acf.native import Native,concepts
from acf.graph import canonical,Budget
from acf.engine import Fabric,MODES
from acf.tasks import parse_task,decide_text
from experimental12 import Research
from human_hermes import fingerprint
import numpy as np

from release_compat import current_panel

# ------------------------=
# FUNC: basic
# DESC: Use ordinary breadth-first search for explicit edges, Jaccard overlap otherwise.
# ------------------=
def basic(text):
    goal,graph = parse_task(text)
    words = set(concepts(goal.intent))
    if graph:
        todo = ['c:'+w for w in words]
        while todo:
            for e in graph.links(todo.pop(),goal.domain):
                name = e.dst[2:]
                if name not in words and name not in goal.forbidden:
                    words.add(name)
                    todo.append(e.dst)
    a,b = [set(concepts(q)) for q in goal.options]
    return len(a&words)/max(1,len(a|words))-len(b&words)/max(1,len(b|words))

# ------------------------=
# FUNC: summarize
# DESC: Count tied and unanswered decisions as misses, retaining individual paired outcomes.
# ------------------=
def summarize(rows,values):
    if len(rows)!=len(values) or not np.isfinite(values).all():
        raise ValueError('incomplete predictions')
    scores = {}
    for name in sorted(set(g for g,_,_ in rows)|{'total'}):
        ix = [i for i,(g,q,y) in enumerate(rows) if name in (g,'total')]
        scores[name] = dict(n=len(ix),correct=sum(int((1-2*rows[i][2])*values[i]>0) for i in ix),
                            answered=sum(int(values[i]!=0) for i in ix))
    return dict(scores=scores,margins=list(map(float,values)))

# ------------------------=
# FUNC: run
# DESC: Pair all arms with the exact same panel and preserve raw numeric outcomes and process measurements.
# ------------------=
def run(ref,lockfile=LOCK,generate=panel,freeze=identity,router=None):
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    lock = read(lockfile)
    rows = generate(lock['seed'])
    if current_panel(lock)!=freeze(lock['seed'],rows):
        raise ValueError('source drift')
    qs = [q for _,q,_ in rows]
    h,p = read(ref/'hermes.json'),read(run_file(ref, 'json'))
    if not h['sha256']==p['sha256']==lock['prompts']==fingerprint(qs) or h['build']!=ref.name:
        raise ValueError('mismatched cohort')
    result = dict(build=out.name,reference=ref.name,lock=digest(lockfile),budget=asdict(Budget()),
                  promoted=False,human_iq=None,joules=None,arms={})
    arms = result['arms']
    arms['Hermes'] = dict(summarize(rows,[a-b for a,b in h['logits']]),seconds=h['seconds'])
    arms['0.11.0'] = dict(summarize(rows,p['margins']),seconds=p['seconds'])
    reader = Research()
    start = time.monotonic()
    prior_cpu = time.process_time()
    child = resource.getrusage(resource.RUSAGE_CHILDREN)
    prior = reader.batch(qs)
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    prior_cpu = time.process_time()-prior_cpu+used.ru_utime+used.ru_stime-child.ru_utime-child.ru_stime
    arms['context12'] = dict(summarize(rows,prior),seconds=time.monotonic()-start)
    del reader
    start = time.monotonic()
    arms['overlap_bfs'] = dict(summarize(rows,[basic(q) for q in qs]),seconds=time.monotonic()-start)
    for mode in (*MODES,'integrated'):
        start_cpu = resource.getrusage(resource.RUSAGE_CHILDREN)
        native = Native()
        try:
            f = Fabric(native)
            result['edges'] = f.source.size
            result['graph_bytes'] = len(canonical(f.source.export()))
            stats,values = [],[]
            t0,c0 = time.monotonic(),time.process_time()
            for i,q in enumerate(qs):
                if mode=='integrated' and router:
                    value,r = router(f,q,prior[i])
                    values.append(value)
                    if r is not None:
                        stats.append(r.stats)
                    continue
                if mode=='integrated':
                    r = decide_text(f,q,'full',prior=(prior[i]/2,-prior[i]/2) if prior[i] else None)
                else:
                    r = decide_text(f,q,mode)
                stats.append(r.stats)
                values.append(0 if r.index is None else (1-2*r.index)*max(1e-12,abs(r.scores[0]-r.scores[1])))
            wall,cpu = time.monotonic()-t0,time.process_time()-c0
        finally:
            native.close()
        end_cpu = resource.getrusage(resource.RUSAGE_CHILDREN)
        worker_cpu = end_cpu.ru_utime+end_cpu.ru_stime-start_cpu.ru_utime-start_cpu.ru_stime
        row = summarize(rows,values)
        elapsed = [s['wall_ms'] for s in stats]
        charge = cpu+sum(s['native_ns'] for s in stats)/1e9
        row.update(seconds=wall,process_cpu_s=cpu,worker_cpu_with_setup_s=worker_cpu,
                   correct_per_cpu_s=row["scores"]["total"]["correct"]/(cpu+worker_cpu),cpu_plus_worker_elapsed_s=charge,
                   correct_per_charged_second=row['scores']['total']['correct']/charge,
                   median_ms=statistics.median(elapsed),p95_ms=sorted(elapsed)[int(.95*len(elapsed))],
                   stops=dict(Counter(s['stop'] for s in stats)))
        for k in ('active_specialists','cycles','activations','bridges','depth','reserved'):
            row[k] = dict(mean=statistics.mean(s[k] for s in stats),peak=max(s[k] for s in stats))
        if mode=='integrated':
            row['explored'] = len(stats)
            row['combined_seconds'] = wall+arms['context12']['seconds']
            row['combined_cpu_s'] = prior_cpu+cpu+worker_cpu
            row['combined_correct_per_cpu_s'] = row['scores']['total']['correct']/row['combined_cpu_s']
        arms[mode] = row
        print(mode,row['scores']['total'],row['seconds'],flush=True)
    for which,name in [(resource.RUSAGE_SELF,'parent'),(resource.RUSAGE_CHILDREN,'child')]:
        result[name+'_peak_rss_bytes'] = resource.getrusage(which).ru_maxrss*(1 if sys.platform=='darwin' else 1024)
    regressions = []
    for control in ('0.11.0','context12'):
        for name,old in arms[control]['scores'].items():
            for metric in ('correct','answered'):
                new = arms['integrated']['scores'][name][metric]
                if new<old[metric]:
                    regressions.append([control,name,metric,old[metric],new])
    result['regressions'] = regressions
    print('regressions',regressions,flush=True)
    if freeze(lock['seed'],rows)!=current_panel(lock):
        raise ValueError('source drift during evaluation')
    (out/'evaluation.json').write_text(json.dumps(result,allow_nan=False,indent=2)+'\n')

    if regressions:
        raise SystemExit(2)

if __name__=='__main__':
    run(ROOT/'runs'/sys.argv[1])
