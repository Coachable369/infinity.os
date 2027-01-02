"""Frozen development selection and held-out native CPU retrieval comparisons."""
from archive_paths import run_file
import json
import os
import sys
import statistics
import random
import hashlib
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT))
from retrieval import Index, Worker, tokens, prompt, combine
from wikiqa import load,subset,HASHES
from rank_train import metrics,PARENT

OUT = ROOT/'bench/results/grounding'

# ------------------------=
# FUNC: run
# DESC: Run the real quantized worker and save per-query logits without sending annotations to inference.
# ------------------=
def run(groups,path,sha,fmt,reuse=True):
    worker = Worker(path,sha,reuse)
    rows,times,skipped = {},[],0
    try:
        for k,items in groups.items():
            q = items[0][0]
            idx = Index([a for _,a,_ in items])
            features = idx.search(q)
            lines = [prompt(tokens(q),r,f,worker.ids,fmt) for r,f in zip(idx.rows,features,strict=True)]
            scores,ns,n = worker.score(lines)
            times.append(ns)
            skipped += n
            rows[k] = (features,scores)
    finally:
        worker.close()
    return rows,dict(skipped=skipped,elapsed_ns=sum(times),median_ns=statistics.median(times))

# ------------------------=
# FUNC: rank
# DESC: Apply the identical inference policy to all queries and return typed article indices.
# ------------------=
def rank(groups,rows,policy):
    scores = {k:combine(features,logits,policy) if policy is not None else logits for k,(features,logits) in rows.items()}
    choices = {k:max(range(len(v)),key=v.__getitem__) for k,v in scores.items()}
    return dict(**metrics(groups,scores),choices=choices)

# ------------------------=
# FUNC: difference
# DESC: Estimate uncertainty by resampling complete paired questions, including ties.
# ------------------=
def difference(groups,a,b):
    rng = random.Random(984362)
    diff = [g[a['choices'][k]][2]-g[b['choices'][k]][2] for k,g in groups.items()]
    draws = sorted(sum(rng.choices(diff,k=len(diff)))/len(diff) for _ in range(5000))
    return dict(gains=diff.count(1),losses=diff.count(-1),interval=[draws[125],draws[4874]])

# ------------------------=
# FUNC: benchmark
# DESC: Choose a model and fusion weights on validation only, lock before reading test scores.
# ------------------=
def benchmark(src,out):
    meta = json.loads((src/'training.json').read_bytes())
    fmt = meta['template']
    paths = {'base':(PARENT,meta['base'])}
    paths.update({k:(run_file(src/k),v['sha256']) for k,v in meta['variants'].items()})
    dev = {k:g for k,g in load('validation').items() if any(y for _,_,y in g)}
    policies = [(s,m,a) for s in (0,.3,.7,1.4) for m in (0,.4,1.) for a in (.15,.35,.7,1.2,2.)]
    candidates = []
    for name,(path,sha) in paths.items():
        rows,_ = run(dev,path,sha,fmt)
        for policy in policies:
            scores = rank(dev,rows,policy)
            candidates.append((scores['correct'],scores['mrr'],name,policy))
    valid,mrr,winner,policy = max(candidates)
    record = dict(build=out.name,template=fmt,selected=winner,sha256=paths[winner][1],policy=policy,
                  trials=len(candidates),validation=dict(n=len(dev),correct=valid,mrr=mrr))
    (out/'selection.json').write_text(json.dumps(record,indent=2)+'\n')
    print(record,flush=True)
    test = load('test')
    train = load('train')
    seen = {tuple(tokens(g[0][0])) for g in [*train.values(),*load('validation').values()]}
    groups = {k:g for k,g in test.items() if any(y for _,_,y in g)}
    overlap = [k for k,g in groups.items() if tuple(tokens(g[0][0])) in seen]
    if overlap!=['Q2940']:
        raise ValueError(('changed exclusion manifest',overlap))
    for key in overlap:
        del groups[key]
    report = dict(selection=record,questions=len(groups),candidates=sum(map(len,groups.values())),
                  excluded=overlap,test=HASHES['test'],results={})
    results = report['results']
    for name,(path,sha) in paths.items():
        rows,perf = run(groups,path,sha,fmt)
        results[name] = rank(groups,rows,None)
        if name==winner:
            results['bm25'] = rank(groups,rows,(0,0,0))
            results['hybrid'] = rank(groups,rows,(*policy[:2],0))
            results['fusion'] = rank(groups,rows,policy)
            report['delta'] = difference(groups,results['fusion'],results['bm25'])
            report['delta_hybrid'] = difference(groups,results['fusion'],results['hybrid'])
            # Alternate cold/warm order to reduce thermal and frequency bias.
            timing = {'reuse':[perf],'cold':[]}
            for reuse in [False,False,True]:
                compared,measurement = run(groups,path,sha,fmt,reuse)
                if compared!=rows:
                    raise ValueError('changed logits')
                timing['reuse' if reuse else 'cold'].append(measurement)
            report['timings'] = timing
    sample = subset('test',40)
    teacher = json.loads((OUT/'test.json').read_bytes())
    if (teacher['hash']!=HASHES['test'] or teacher['scores'].keys()!=sample.keys() or not sample.keys()<=groups.keys()
        or any(len(teacher['scores'][k])!=len(g) for k,g in sample.items())):
        raise ValueError('wrong teacher sample')
    report['sample'] = {name:sum(g[sc['choices'][k]][2] for k,g in sample.items()) for name,sc in results.items()}
    report['sample']['hermes'] = metrics(sample,teacher['scores'])['correct']
    report['sample_n'] = len(sample)
    report['pass'] = all(results['fusion'][metric]>=results[b][metric]
                         for b in ('base','bm25','hybrid') for metric in ('correct','mrr'))
    (out/'report.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    print({k:(r['correct'],r['mrr']) for k,r in results.items()},report['sample'],report['delta'],report['pass'])
    if not report['pass']:
        sys.exit(2)

if __name__=='__main__':
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    benchmark(ROOT/'runs'/sys.argv[1],out)
