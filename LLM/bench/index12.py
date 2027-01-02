"""Apply the candidate to the unchanged volunteer panel. A diagnostic cannot promote a model."""
from archive_paths import run_file
import json
import os
from matched import panel, evaluate, lexical
from standard import ROOT, read, digest
from measure12 import evaluate as predict
from simverb import PARENT, paths
from verbal import Lexicon
from human_hermes import fingerprint

# ------------------------=
# FUNC: measure
# DESC: Compare the identical panel in raw and Relations modes. Preserve declines and every decision.
# ------------------=
def measure():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    path = ROOT/'bench/results/releases/0.11.0/assessment.json'
    if digest(path)!=PARENT['evidence_sha256']:
        raise ValueError('parent evidence drift')
    prior = read(path)['forms'][0]['after']
    tasks,norms = panel()
    prompts = [q for t in tasks for q in t.prompts]
    head = ROOT/'bench/results/candidate12/candidate.json'
    if digest(head)!=read(head.with_name('transfer.json'))['head']:
        raise ValueError('readout drift')
    lex = Lexicon(run_file(paths(PARENT)[1]),PARENT['model'])
    values = predict(lex,read(head),prompts)
    assisted = [s or v for s,v in zip(lexical(prompts),values,strict=True)]
    result = dict(build=out.name,model=PARENT['model'],head=digest(head),prompts=fingerprint(prompts),
                  human_iq=None,promoted=False,failed_checks=[])
    for mode,margins in [('unassisted',values),('assisted',assisted)]:
        data = evaluate(tasks,norms,margins)
        before = prior[mode]['human']
        result[mode] = data
        for section,metric in before['scores'].items():
            if data['scores'][section]['raw'] < metric['raw']:
                result['failed_checks'].append([mode,section,'regression'])
        delta = data['scores']['total']['norm_score']-before['scores']['total']['norm_score']
        if delta<10:
            result['failed_checks'].append([mode,'total','minimum gain'])
        print(mode,[(k,v['raw'],v['norm_score']) for k,v in data['scores'].items()],
              'changed',sum(a!=b for a,b in zip(before['decisions'],data['decisions'],strict=True)))
    (out/'index.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')

if __name__=='__main__':
    measure()
