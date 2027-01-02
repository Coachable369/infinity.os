"""Compare two separate DAM runs and archived outcomes without altering either experiment."""
from archive_paths import run_file
import subprocess
import sys
import json
from qa14_base import ROOT, read, output, save, require, paths, digest, identities
from reader_release import REGISTRY as READER


# ------------------------=
# FUNC: run_data
# DESC: Resolve one unambiguous run in this checkout.
# ------------------=
def run_data(number,name):
    file, = (ROOT/'runs').glob(f'*-{int(number)}/{name}.json')
    return read(file)


# ------------------------=
# FUNC: decisions
# DESC: Drop elapsed and CPU timing only, retaining recorded work and stopping behavior.
# ------------------=
def decisions(data):
    return {key:[v[2:] for v in rows] for key,rows in data['stats'].items()}


# ------------------------=
# FUNC: outcomes
# DESC: Identify all archived hit vectors, including the reference controls.
# ------------------=
def outcomes(data, prefix=''):
    result = {}
    if isinstance(data,dict):
        for key,value in data.items():
            if key=='hits':
                result[prefix] = value
            elif isinstance(value,dict):
                result.update(outcomes(value,prefix+'/'+key))
    return result


# ------------------------=
# FUNC: compare
# DESC: Require matching sets and lengths before counting unequal values.
# ------------------=
def compare(a,b):
    require(a and a.keys()==b.keys())
    return dict(vectors=len(a),items=sum(map(len,a.values())),
                changed=sum(x!=y for k in a for x,y in zip(a[k],b[k],strict=True)))


# ------------------------=
# FUNC: finish
# DESC: Audit typed launcher, repeatability, fixed release inputs and historical target agreement.
# ------------------=
def finish(ids):
    out = output()
    initial,first,second,study,retention,guard,timing = ids
    matches = {}
    require(run_data(first,'lock')==run_data(second,'lock'))
    for n in [0,10,100,1000,10000]:
        a,b = [run_data(i,f'stage{n}') for i in (first,second)]
        matches[n] = dict(compare(a['hits'],b['hits']),work=decisions(a)==decisions(b),
                          audit=a['audit']==b['audit'],totals=a['total']==b['total'],
                          repeats=[a['replays'],b['replays']])
    archived = {}
    for tag,num in [('study',study),('retention',retention),('guard',guard)]:
        a,b = read(ROOT/'bench/results/dam'/(tag+'.json')),run_data(num,tag)
        archived[tag] = compare(outcomes(a),outcomes(b))
    save(out,'comparison',dict(inputs=ids,matching=matches,archived=archived))
    question = 'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) c42 B) d42 Answer A or B.'
    problem = dict(domain='math',cues=['scale','difference'],examples=[[[2,4],[3,7]],[[5,6],[9,11]]],query=[8,9])
    cli = {}
    for mode,option,payload in [('--promoted','--choice',question),('--adaptive','--problem',json.dumps(problem))]:
        cli[mode] = json.loads(subprocess.check_output([ROOT/'ariaes',mode,option,payload],timeout=90))
    pins = identities()
    checks = {}
    for version,entry in read()['versions'].items():
        bank,model = paths(entry)
        checks[version] = [digest(bank/'core.bin')==entry['bank'],digest(run_file(model))==entry['model']]
    stable = pins==run_data(initial,'architecture')['identities']==run_data(timing,'final')['pins']
    result = dict(pins=pins,stable=stable,registered=checks,reader=digest(READER),cli=cli)
    save(out,'verified',result)
    print(len(pins),stable,checks,cli,matches,archived)
    require(stable and all(all(pair) for pair in checks.values()))
    require(cli['--promoted']['choice']==0 and cli['--adaptive']['value']==[15,17])
    require(all(not v['changed'] for v in archived.values()))
    require(all(not v['changed'] and v['work'] and v['audit'] and v['totals'] for v in matches.values()))


if __name__=='__main__':
    finish([int(i) for i in sys.argv[1:]])
