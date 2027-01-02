"""Verify the frozen candidate without mutating registry state or executing any candidate code."""
from archive_paths import run_file
import os
import json
import math
from standard import ROOT, read, digest, panel, evaluate, pick, locked, seal, OUT
from versions import paths,validate
from reason_gate import challenge, paired,generate
from view_compare import challenges, fingerprint
from test_spatial import check

# ------------------------=
# FUNC: verify
# DESC: Replay the locked human scores, per-form gates and native transfer check against the recorded parent.
# ------------------=
def verify():
    root=ROOT/'bench/results/candidates/0.4.0-rc.2'
    trial=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    trial.mkdir()
    scores=read(root/'assessment.json')
    comparison=read(root/'comparison.json')
    meta=read(root/'core.json')
    data=read(ROOT/'artifacts/versions.json')
    parent=data['versions']['0.3.0']
    base,model=paths(parent)
    candidate=ROOT/'runs'/meta['build']
    assert data['rejected']['0.4.0-rc.2']['build']==candidate.name
    assert scores['frozen']==[parent['model'],parent['bank'],digest(run_file(candidate)),digest(candidate/'core.bin')]
    assert digest(ROOT/'runs'/meta['language']['build']/'meaning.pt')==meta['language']['optimizer_sha256']
    tasks,norms=panel()
    suite=list(challenges())
    prompts=[q for _,q,_ in suite]+[p for t in tasks for p in t.prompts]
    assert fingerprint(prompts)==comparison['hermes']['prompts']
    for name,row in comparison['models'].items():
        margins=row['margins']
        assert len(margins)==len(prompts) and all(map(math.isfinite,margins))
        for key in ['verbal','spatial']:
            subset=[(pick([v,0.]),1-int(y)) for (k,_,y),v in zip(suite,margins[:len(suite)],strict=True) if k==key]
            assert row[key]==dict(n=len(subset),answered=sum(a!=-1 for a,b in subset),correct=sum(a==b for a,b in subset))
        assert evaluate(tasks,norms,margins[len(suite):])==row['human']
    sheets=[locked(trial/'locked'),generate(trial,read(OUT/'replication.json')['seed']),
            challenge(trial,15800028201764375040),challenge(trial,scores['seed'])]
    for sheet,row in zip(sheets,scores['forms'],strict=True):
        assert seal(sheet)==row['form'] and paired(sheet,row['before'],row['after'])==row['gate']
        assert row['gate']['passed'] and row['after']['unassisted']['human']==comparison['models']['candidate']['human']
    assert scores['generation']['passed'] and not scores['generation']['regressions']
    assert [x['gate']['improved'] for x in scores['forms']]==[False,True,True,True]
    registry=dict(promoted='0.3.0',versions={'0.3.0':parent})
    entry=dict(parent='0.3.0',model=meta['backbone_sha256'],bank=meta['sha256'])
    try:
        validate(registry,'0.4.0',entry,scores)
    except ValueError:
        pass
    else:
        raise AssertionError('promoted despite the required gain failing')
    transfer=check(candidate,candidate,base,model)
    (trial/'transfer.json').write_text(json.dumps(transfer,indent=2,allow_nan=False)+'\n')
    print(trial,transfer)

if __name__=='__main__':
    verify()
