"""Frozen shared human-reference panel for the two Ariaes paths and local Hermes."""
from archive_paths import run_file
from collections import Counter
import json
import os
import struct
import subprocess
import sys
from cognitive import ROOT, BIN, clean_cohorts, margins, digest
from human import decide, score, rank, TARGET
from human_data import load_study, load_vocabulary
from human_hermes import measure, fingerprint

RESULTS = ROOT/'bench/results/matched'
ORIGINAL = ROOT/'bench/results/cognition/fresh/human.json'

# ------------------------=
# FUNC: panel
# DESC: Freeze whole-item exclusions and renorm respondents before presenting any trials.
# ------------------=
def panel():
    locked = json.loads(ORIGINAL.read_bytes())
    tasks = load_study()[0]+load_vocabulary()[0]
    if fingerprint([p for t in tasks for p in t.prompts])!=locked['prompts_sha256']:
        raise ValueError('question order changed')
    keep = set(range(len(tasks)))-set(locked['excluded_indices'])
    selected = [t for i,t in enumerate(tasks) if i in keep]
    return selected,clean_cohorts(tasks,keep)

# ------------------------=
# FUNC: lexical
# DESC: Request signed evidence from the production Relations path before neural fallback.
# ------------------=
def lexical(prompts):
    raw = subprocess.check_output([BIN/'ariaes','--frames','relation-support'],
                                  input=('\n'.join(prompts)+'\n').encode())
    return struct.unpack(f'<{len(prompts)}i',raw)

# ------------------------=
# FUNC: evaluate
# DESC: Apply one decision policy and preserve every unsupported candidate as a zero margin.
# ------------------=
def evaluate(tasks,norms,values):
    offset = 0
    decisions = []
    coverage = Counter()
    for t in tasks:
        end = offset+len(t.prompts)
        support = values[offset:end]
        coverage[t.section] += sum(v!=0 for v in support)
        decisions.append(decide(t.section,support))
        offset = end
    if offset!=len(values):
        raise ValueError('trial count changed')
    scores = score(tasks,norms,decisions)
    passed = (scores['total']['lower_bound_reaches_target'] and not scores['total']['outside_observed_range']
              and not any(scores[k]['constant_response'] for k in 'VRM'))
    return dict(scores=scores,coverage=coverage,decisions=decisions,target_met=passed)

# ------------------------=
# FUNC: benchmark
# DESC: Use the same checkpoint in both paths, with the same neural margins whenever the tools abstain.
# ------------------=
def benchmark(mode,live):
    if mode not in ('cognitive','recall'):
        raise ValueError('unrecognized checkpoint')
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    tasks,norms = panel()
    prompts = [q for t in tasks for q in t.prompts]
    print(folder,len(tasks),len(prompts),fingerprint(prompts),flush=True)
    ref = measure(prompts,folder) if live else json.loads((RESULTS/'hermes.json').read_bytes())
    if ref['sha256']!=fingerprint(prompts):
        raise ValueError('Hermes reference mismatch')
    hermes = [a-b for a,b in ref['logits']]
    neural = margins(mode,prompts)
    support = lexical(prompts)
    assisted = [s or v for s,v in zip(support,neural,strict=True)]
    model = ROOT/'artifacts'/('cognition' if mode=='cognitive' else mode)
    report = dict(build=folder.name,prompts_sha256=ref['sha256'],hermes_build=ref['build'],
                  checkpoint=digest(run_file(model)),bank=(model/'core.sha256').read_text().strip(),
                  questions=len(tasks),trials=len(prompts),target=TARGET,human_iq=None,
                  ceiling=rank(norms['total'],max(norms['total']),sum(t.maximum for t in tasks if t.section!='pairs')),
                  tools=sum(bool(s) for s in support),support=support,neural=neural)
    for name,scores in [('assisted',assisted),('unassisted',neural),('hermes',hermes)]:
        result = evaluate(tasks,norms,scores)
        report[name] = result
        print(name,[(k,s['raw'],s['norm_score']) for k,s in result['scores'].items()],result['coverage'])
    (folder/'matched.json').write_text(json.dumps(report,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    benchmark(sys.argv[1],'--live' in sys.argv)
