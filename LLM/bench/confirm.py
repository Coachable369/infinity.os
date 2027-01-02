"""One post-training replication. Commit the form and weights before sending any queries."""
from archive_paths import run_file
import json
import os
import secrets
import sys
from standard import ROOT, PARENT, OUT, assess, read, digest, score, gate, seal
from form import form,locked
from standard_hermes import timed,pick

# ------------------------=
# FUNC: generate
# DESC: Independently generate after binding the frozen model files and reject repeated prompts.
# ------------------=
def generate(folder,seed):
    sheet = form(seed,folder/'replication',True)
    original = locked(folder/'original')
    # ------------------------=
    # FUNC: trials
    # DESC: Compare complete items rather than shared stems or repeated table lookups.
    # ------------------=
    def trials(s):
        return {q for _,q,_ in s['items']}|{q for q,_ in s['speed']}|{q for q,_,_,_ in s['memory']}
    if trials(sheet)&trials(original):
        raise ValueError('repeated prompt')
    return sheet

if __name__=='__main__':
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    frozen = read(OUT/'augmented.json')
    candidate = ROOT/'runs'/read(OUT/'core.json')['build']
    parent = ROOT/'runs'/read(PARENT/'core.json')['build']
    files = [candidate/'core.bin',run_file(PARENT),ROOT/'artifacts/operators/operators.pt',
             ROOT/'structured.py',ROOT/'facility.py',ROOT/'bench/form.py',ROOT/'artifacts/relations/words.bin']
    fingerprints = {p.name:digest(p) for p in files}
    if any(fingerprints[p.name]!=frozen[k] for p,k in zip(files[:3],['bank','weights','operators'])):
        raise ValueError('unfrozen checkpoint')
    seed = int(sys.argv[1]) if len(sys.argv)==2 else secrets.randbits(64)
    sheet = generate(folder,seed)
    run = dict(build=folder.name,seed=seed,form=seal(sheet),frozen=fingerprints)
    (folder/'lock.json').write_text(json.dumps(run,indent=2)+'\n')
    print(folder,seed,flush=True)
    run['before'] = assess(sheet,PARENT,parent)
    run['after'] = assess(sheet,PARENT,candidate,True)
    run['gate'] = gate(run['before'],run['after'],sheet)
    (folder/'ariaes.json').write_text(json.dumps(run,indent=2)+'\n')
    print(run['gate'],flush=True)
    from hermes_matrix import forward,NATIVE
    from memory_cpu import recall
    hermes = dict(form=seal(sheet),speed=timed([NATIVE,'coding'],sheet))
    hermes['items'] = [pick(row[:2]) for row in forward([q for _,q,_ in sheet['items']])]
    hermes['memory'] = recall([(s,d,qs) for s,d,qs,_ in sheet['memory']])
    run.update(hermes=hermes,domains=score(sheet,hermes))
    if fingerprints!={p.name:digest(p) for p in files}:
        raise ValueError('weights or implementation changed during assessment')
    (folder/'replication.json').write_text(json.dumps(run,indent=2,allow_nan=False)+'\n')
    print(run['domains'])
    if not run['gate']['passed']:
        sys.exit(2)
