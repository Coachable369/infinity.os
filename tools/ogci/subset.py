"""Reduced-budget secondary control. Hold outputs separate from primary OGCI."""
import argparse
from pathlib import Path
import json
from bank import digest
from score import load,interval,correct

# ------------------------=
# FUNC: subset
# DESC: Select one example per generator and seed and evaluate both orders for every system.
# ------------------=
def subset(form,pin,out,runs):
    lock,keys=load(form,pin)
    inputs=json.loads((form/'inputs.json').read_text())
    indexes={}
    for i,k in enumerate(keys):
        if k['split']=='final':
            indexes.setdefault((k['family'],k['seed']),i)
    samples=[]
    answers=[]
    for i in indexes.values():
        s,rest=inputs[i][0].split(' A) ')
        a,b=rest.removesuffix(' Answer A or B.').split(' B) ')
        samples.extend([inputs[i],[f'{s} A) {b} B) {a} Answer A or B.',0]])
        answers.extend([keys[i],dict(keys[i],key=1-keys[i]['key'])])
    path=out/'inputs.json'
    raw=json.dumps(samples)
    if not runs:
        out.mkdir(mode=0o700,parents=True,exist_ok=False)
        path.write_text(raw)
        print(len(samples),digest(path))
        return
    if path.read_text()!=raw:
        raise ValueError('different subset')
    report={}
    for run in runs:
        r=json.loads(run.read_text())
        if r['inputs']!=digest(path):
            raise ValueError('different model input')
        hits=correct(answers,r['predictions'])
        if len(hits)!=192:
            raise ValueError('subset incomplete')
        both=[a*b for a,b in zip(hits[::2],hits[1::2])]
        report[r['model']]=dict(correct=sum(hits),both=sum(both),answered=sum(bool(v) for v in r['predictions']),
                                  both_rate=interval([(a+b)/2 for a,b in zip(both[::2],both[1::2])]))
    (out/'subset.json').write_text(json.dumps(report,indent=2))
    print(report)

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('form',type=Path)
    p.add_argument('pin')
    p.add_argument('out',type=Path)
    p.add_argument('runs',nargs='*',type=Path)
    a=p.parse_args()
    subset(a.form,a.pin,a.out,a.runs)
