"""Check new pathway decisions against historical Ariaes panels without replacing the earlier reader."""
import json
import os
from acf_replica import ROOT,OUT,read,digest,panel,identity
from acf_verify import RECHECK
from acf_eval import summarize
from acf_actions import split,seal,protocol
from acf_action_eval import summary
from acf.reader import Reader
from acf.tasks import parse_task
from fabric_action_reader import ActionReader,PATH,PIN,PACK
from replay12 import run
import numpy as np

from release_compat import current_panel, current_pins

# ------------------------=
# FUNC: check
# DESC: Require matched predictions, intact inputs and no lost accuracy or coverage on any prior domain.
# ------------------=
def check(reader):
    lock = read(RECHECK)
    rows = panel(lock['seed'])
    if identity(lock['seed'],rows)!=current_panel(lock):
        raise ValueError('previous reader changed')
    report = read(OUT/'action-fit.json')
    ref = OUT/'action-lock.json'
    frozen = read(ref)
    if digest(ref)!=report['split'] or report['model']!=PIN or digest(PATH)!=PACK:
        raise ValueError('changed action checkpoint')
    if any(digest(ROOT/k)!=v for k,v in current_pins(report['files']).items()) or digest(ROOT/'bench/acf_actions.py')!=current_pins({'bench/acf_actions.py':frozen['code']})['bench/acf_actions.py']:
        raise ValueError('changed experiment')
    if digest(OUT/'action-fit.json')!='6aebeb93aa12d03ae959aed5f8ce5e88744ad485ae61b9e2bd72f2f75bf9a0f2':
        raise ValueError('untrusted control predictions')
    train,parts = split(frozen['seed'])
    items = sum(parts,[])
    if seal(train)!=frozen['train'] or seal(items)!=frozen['keys'] or protocol(items)['prompts']!=frozen['prompts']:
        raise ValueError('holdout drift')
    pred = {k:np.asarray(v) for k,v in report['predictions'].items()}
    selected = reader.batch([q for _,q,_ in items])
    labels = np.asarray([1-2*y for _,_,y in items])
    all_rows = np.ones(len(labels),bool)
    raw = [reader.actions.choose(parse_task(q)[0],reader.coef) for _,q,_ in items]
    if not np.array_equal([0 if v is None else 1-2*v for v in raw],pred['actions']):
        raise ValueError('standalone route diverged')
    general = np.sign(Reader.batch(reader,[q for _,q,_ in items]))
    expected = np.where(pred['actions']==0,general,pred['actions'])
    if not np.array_equal(np.sign(selected),expected):
        raise ValueError('reader fallback diverged')
    combined = dict(pred,actions=np.sign(selected),general=general)
    first = np.arange(len(labels))<len(parts[0])
    for name,mask in [('all',all_rows),('first',first),('replica',~first)]:
        if summary(pred,labels,mask)!=report['sections'][name]:
            raise ValueError('inconsistent counts')
    integrated = {k:summary(combined,labels,m) for k,m in
                  [('all',all_rows),('first',first),('replica',~first)]}
    previous = read(OUT/'replicated.json')['arms']
    measured = summarize(rows,reader.batch([q for _,q,_ in rows]))
    declined = []
    for k,v in integrated.items():
        for metric in ('correct','coverage'):
            if v[metric]['actions']<v[metric]['general']:
                declined.append([k,metric])
    before = read(OUT/'scores.json')
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    run(reader,ROOT/'fabric_action_reader.py')
    score = read(folder/'scores.json')
    for k,v in score['transfer'].items():
        for metric in ('correct','answered'):
            if v['candidate'][metric]<before['transfer'][k]['candidate'][metric]:
                declined.append([k,metric])
    for k,v in measured['scores'].items():
        for metric in ('correct','answered'):
            if v[metric]<previous['integrated']['scores'][k][metric]:
                declined.append([k,metric])
    for i,f in enumerate(score['forms']):
        if not f['gate']['passed'] or not f['gate']['improved']:
            declined.append(['form',i])
    output = dict(build=folder.name,reader=score['reader'],model=PIN,gate=digest(folder/'scores.json'),
                  integrated=integrated,original=digest(OUT/'replicated.json'),scores=measured['scores'],requests=reader.requests,
                  action_route=reader.routed,declined=declined,transfer={k:r['candidate'] for k,r in score['transfer'].items()},
                  forms=[f['after']['unassisted']['human']['scores']['total']['norm_score'] for f in score['forms']],
                  human_iq=None,promoted=False)
    (folder/'action-gate.json').write_text(json.dumps(output,indent=2)+'\n')
    print(output["forms"],declined,output["scores"]["total"],integrated["all"]["correct"])
    if declined:
        raise SystemExit(1)

if __name__=='__main__':
    reader = ActionReader()
    try:
        check(reader)
    finally:
        reader.close()
