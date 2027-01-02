"""Post-selection replication on previously unscored premises. Never fit on this panel."""
from archive_paths import run_file
import json
import os
import random

import numpy as np

from standard import ROOT,BIN,digest,read
from simverb import baseline
from language12 import protocol,normalized,table,trials
from replicate12 import sample
from cross_domain import physical
from transfer12 import causal
from experimental12 import RESULT,Research,parse
from verbal_study import summarize
from release_compat import current_pins

SEED = 7130441

# ------------------------=
# FUNC: new_rows
# DESC: Exclude all prior stimuli, sample by source label and balance the position of correct answers.
# ------------------=
def new_rows():
    used = {normalized(parse(q)[1]) for _,q,_ in trials()+sample()+physical()+causal(True)}
    rng = random.Random(SEED)
    rows = []
    for source in ('ecare-validation','snli-validation','piqa'):
        quota = [48,24,24] if source=='snli-validation' else [48,48]
        data = table(source).to_pylist()
        rng.shuffle(data)
        for row in data:
            y = row['label']
            p = row.get('premise',row.get('goal'))
            if y<0 or not quota[y] or normalized(p) in used:
                continue
            if source=='snli-validation':
                order = quota[y]%2
                choices = 'No B) Yes' if order else 'Yes B) No'
                q = f"Premise: {p} Hypothesis: {row['hypothesis']} Does the premise entail the hypothesis? A) {choices}. Answer A or B."
                answer = int(y==0)^order
            else:
                a,b = (row['sol1'],row['sol2']) if source=='piqa' else (row['choice1'],row['choice2'])
                q = f"{p} Which is the more likely {row.get('question','solution')}? A) {a} B) {b} Answer A or B."
                answer = 1-y
            q = ' '.join(q.split())
            if not q.isascii() or len(q.encode())>950:
                continue
            used.add(normalized(p))
            rows.append((source,q,answer))
            quota[y] -= 1
            if not any(quota):
                break
        if any(quota):
            raise ValueError('insufficient distinct premises')
    return rows

# ------------------------=
# FUNC: freeze
# DESC: Bind the reader, fitted parameters and inference code to the completed historical replay.
# ------------------=
def freeze(rows):
    replay = read(RESULT/'scores.json')
    if current_pins({'experimental12.py':replay['reader']})['experimental12.py']!=digest(ROOT/'experimental12.py') or replay['binary']!=digest(BIN/'assess'):
        raise ValueError('refuse changed reader')
    hashes = {name:digest(RESULT/(name+'.json')) for name in ('fit','activation','story','scores')}
    return dict(protocol(rows),seed=SEED,replay=replay['build'],artifacts=hashes,code=digest(ROOT/'bench/frozen12.py'))

# ------------------------=
# FUNC: run
# DESC: Score all arms on exactly the same questions and compare paired answers without refitting.
# ------------------=
def run():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    rows = new_rows()
    lock = freeze(rows)
    (out/'lock.json').write_text(json.dumps(lock,indent=2)+'\n')
    qs = [q for _,q,_ in rows]
    baseline(qs,out)
    p,h = read(run_file(out, 'json')),read(out/'hermes.json')
    if lock!=freeze(rows) or h['sha256']!=lock['prompts'] or p['sha256']!=lock['prompts']:
        raise ValueError('changed evidence')
    engine = Research()
    values = engine.batch(qs)
    report = dict(build=out.name,lock=lock,results={},regressions=[],promoted=False)
    for name in sorted({g for g,_,_ in rows}):
        idx = [i for i,(g,_,_) in enumerate(rows) if g==name]
        y = np.array([rows[i][2] for i in idx])
        if len(y)!=96 or sum(y)!=48:
            raise ValueError('unbalanced sample')
        arms = dict(parent=np.array(p['margins'])[idx],Hermes=np.subtract(*np.array(h['logits']).T)[idx],
                    candidate=np.array(values)[idx])
        if name=='ecare-validation':
            x = np.stack([engine.events.features(engine.lex,engine.net,*parse(qs[i])[:4]) for i in idx])
            w = read(RESULT/'activation.json')['fits']['direct']['weights'][:12]
            arms.update(neural=x[:,-1],direct=x[:,-1]+np.clip(x@w,-.1,.1))
        row = summarize(y,arms)
        row['paired'] = {k:summarize(y,dict(parent=v,candidate=arms['candidate']))
                         for k,v in arms.items() if k!='candidate'}
        row['margins'] = {k:v.tolist() for k,v in arms.items()}
        for metric in ('correct','answered'):
            if row['candidate'][metric]<row['parent'][metric]:
                report['regressions'].append([name,metric])
        print(name,{k:row[k] for k in arms},flush=True)
        report['results'][name] = row
    (out/'frozen.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')
    if report['regressions']:
        raise SystemExit(1)

if __name__=='__main__':
    run()
