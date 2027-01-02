"""Separate development, transfer and open-ended gates. No pooled 'intelligence' multiplier."""
import json
from generalization import comparison, OUT, HERE
from review import score


# ------------------------=
# FUNC: report
# DESC: Recompute error ratios separately across locked comparisons and require all gates.
# ------------------=
def report():
    original=HERE/'results/relations'
    development=json.loads((original/'trials.json').read_bytes())
    choices=json.loads((OUT/'decisions.json').read_bytes())
    if len(development)!=1600 or len(choices)!=len(development):
        raise ValueError('wrong number of decisions')
    result={}
    for group in sorted({r['group'] for r in development}|{'overall'}):
        part=[(r,d) for r,d in zip(development,choices,strict=True) if group in ('overall',r['group'])]
        result[group]=comparison(len(part),sum(r['key']==d for r,d in part),sum(r['key']==r['hermes'] for r,d in part))
    for file in ['novel','generalization']:
        rows=json.loads((OUT/(file+'.json')).read_bytes())['trials']
        mode=next(k for k in ('ariaes','aries','orbit') if k in rows[0]) if file=='generalization' else 'relations-core'
        if len(rows)!=120:
            raise ValueError('partial transfer set')
        result[file]=comparison(len(rows),sum(r['key']==r[mode] for r in rows),sum(r['key']==r['hermes'] for r in rows))
    ariaes=score(OUT)['relations-core']['overall']
    hermes=score(HERE/'results/horizon/faculties')['hermes']['overall']
    if ariaes['total']!=hermes['total']:
        raise ValueError('mismatched open sets')
    result['open']=comparison(ariaes['total'],ariaes['correct'],hermes['correct'])
    transfer=json.loads((OUT/'transfer.json').read_bytes())['scores']
    result['contest']=comparison(25,*[transfer[e]['contest']['correct'] for e in (next(k for k in ('ariaes','aries','orbit') if k in transfer),'hermes')])
    return dict(measurements=result,all_gates_met=all(v['tenfold'] for v in result.values()))


if __name__=='__main__':
    print(json.dumps(report(),indent=2))
