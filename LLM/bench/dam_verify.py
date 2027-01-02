"""Audit study outcomes against the frozen protocols, controls, release registry and local raw runs."""
from archive_paths import run_file
import json
import os
from pathlib import Path

from dam_study import ARMS,COUNTS,DEST,ROOT,REF,causal,structured,read,digest,lock,paired,runtime_panel
from reader_release import security_pins
from release_compat import current_pins
from dam_retention import designs
from dam_guard import digest_rows
from versions import REGISTRY,paths
from acf.native import MODEL
from acf_replica import OUT
from replay12 import check_transfer


# ------------------------=
# FUNC: require
# DESC: Reject inconsistent records even under optimized Python.
# ------------------=
def require(ok):
    if not ok:
        raise ValueError('inconsistent DAM evidence')


# ------------------------=
# FUNC: validate
# DESC: Recount paired observations including abstentions from the recorded binary decisions.
# ------------------=
def validate(row,arm,groups):
    hits = row[arm]['hits']
    require(len(hits)==len(groups) and all(type(v)==int and v in (0,1) for v in hits))
    require(row[arm]['correct']==sum(hits))
    if 'faculty' in row[arm]:
        require(row[arm]['n']==len(groups) and sum(hits)<=row[arm]['answered']<=len(groups))
        for name in set(groups):
            require(row[arm]['faculty'][name]==sum(h for h,g in zip(hits,groups) if g==name))
            require(row[arm]['denominator'][name]==groups.count(name))
        require(row[arm]['correct_per_cpu_s']==sum(hits)/row[arm]['cpu_s'])
    return hits


# ------------------------=
# FUNC: verify
# DESC: Require full controls and held-out evidence. This audit has no release-writing capabilities.
# ------------------=
def verify():
    spec = read(DEST/'panel.json')
    seed = spec['seed']
    require(lock(seed)==runtime_panel(spec) and read(REF/'panel.json')==spec)
    bank,model = paths(MODEL)
    require(digest(run_file(model))==spec['parent'] and digest(bank/'core.bin')==spec['bank'])
    study = read(DEST/'study.json')
    retention = read(DEST/'retention.json')
    follow = read(DEST/'guard.json')
    sealed = read(DEST/'guard-lock.json')
    for record,script in [(study,'dam_study'),(retention,'dam_retention'),(follow,'dam_guard')]:
        path = Path(__file__).with_name(script+'.py')
        name = str(path.relative_to(ROOT))
        require(current_pins(security_pins({name:record['code']}))[name]==digest(path) and not record['promoted'])
    require(study['pair_unchanged'] and study['lock']==digest(DEST/'panel.json')==follow['original'])
    require(retention['study']==digest(DEST/'study.json') and study['reference']==REF.name)
    require(retention['lock']==digest(ROOT/'runs'/retention['build']/'lock.json'))
    require(sealed==read(ROOT/'runs'/follow['build']/'lock.json') and current_pins({'guarded.py':sealed['policy']})['guarded.py']==digest(ROOT/'guarded.py'))
    design = designs(seed+991)
    require(digest_rows([next(design) for _ in range(64)])==sealed['replayed'])
    require(digest_rows([next(design) for _ in range(128)])==sealed['reserve'])
    rows = causal(seed)
    groups = [g for g,_,_ in rows]
    rules = [t.domain for t,_ in structured(seed)]
    reference = read(REF/'hermes.json')
    require(reference['sha256']==spec['prompts'] and reference['build']==REF.name)
    hermes = [int((a-b)*(1-2*y)>0) for (a,b),(_,_,y) in zip(reference['logits'],rows,strict=True)]
    for n in map(str,COUNTS):
        r = retention['retention'][n]
        require(r['top1']==retention['recall_n'] and not r['other'])
        require(study['curves']['causal'][n]['Hermes']['correct']==sum(hermes))
        for series,labels in [(study['curves']['causal'],groups),(study['curves']['operators'],rules),
                              (retention['synthesis'],['synthesis']*64)]:
            row = series[n]
            scores = {arm:validate(row,arm,labels) for arm in ARMS}
            for arm in ARMS[:-1]:
                require(row['paired'][arm]==paired(scores['combined'],scores[arm]))
            for static in ('ACF','CPP'):
                require(scores[static]==series['0'][static]['hits'])
    for k,labels in [('rules',rules),('replay',['synthesis']*64),('reserve',['synthesis']*128)]:
        scores = {a:validate(follow[k],a,labels) for a in ('fixed','wide','guarded')}
        for a in ('fixed','wide'):
            require(paired(scores['guarded'],scores[a])==follow[k]['paired'][a])
        require(not follow[k]['paired']['fixed']['losses'])
    for key,script in [('failed-replay','adaptive'),('guarded-replay','guarded')]:
        report = read(DEST/(key+'.json'))
        raw = ROOT/'runs'/report['build']/'scores.json'
        require(digest(raw)==report['scores'] and report['registry']==digest(REGISTRY))
        require(report['prior']==digest(OUT/'action-gate.json') and current_pins({script+'.py':report['reader']})[script+'.py']==digest(ROOT/(script+'.py')))
        check_transfer(read(raw)['transfer'])
        require(len(report['passed_forms'])==4 and all(report['passed_forms']))
        require(not report['eligible'] and not report['promoted'])
        require(bool(report['declines'])==(key=='failed-replay'))
    return dict(verified=True,promoted=False,registry=digest(REGISTRY),reference=paired(
        study['curves']['causal']['10000']['combined']['hits'],hermes),build=os.environ['INFINITY_BUILD_ID'])


if __name__=='__main__':
    report = verify()
    out = ROOT/'runs'/report['build']
    out.mkdir()
    (out/'audit.json').write_text(json.dumps(report,indent=2)+'\n')
    print(report)
