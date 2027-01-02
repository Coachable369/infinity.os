"""Ariaes Core release registry. Only the CPU evaluator can advance the active checkpoint."""
from bench.archive_paths import run_file
from pathlib import Path
import hashlib
import json
import os
import re
import sys

ROOT = Path(__file__).resolve().parent
REGISTRY = ROOT/'artifacts/versions.json'

# ------------------------=
# FUNC: read
# DESC: Load a single consistent snapshot of the active release and immutable history.
# ------------------=
def read(path=None):
    return json.loads((path or REGISTRY).read_bytes())

# ------------------------=
# FUNC: semver
# DESC: Permit canonical stable SemVer triples without ambiguous leading zeros.
# ------------------=
def semver(value):
    if not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)',value):
        raise ValueError('expected a stable major.minor.patch release')
    return tuple(map(int,value.split('.')))

# ------------------------=
# FUNC: paths
# DESC: Bind a local bank to its registered backbone, rejecting stale manifests or missing weights.
# ------------------=
def paths(entry):
    bank = ROOT/'runs'/entry['build']
    model = ROOT/'artifacts/recall' if entry.get('legacy') else bank
    meta = read(bank/'core.json')
    if (meta['sha256'],meta['backbone_sha256'])!=(entry['bank'],entry['model']):
        raise ValueError('changed checkpoint')
    return bank,model

# ------------------------=
# FUNC: current
# DESC: Resolve the promoted model once so the CLI, evaluation and continuation agree on its identity.
# ------------------=
def current():
    data = read()
    return data['versions'][data['promoted']]

# ------------------------=
# FUNC: reserve
# DESC: Give every evaluation an immutable prerelease number before its results are known.
# ------------------=
def reserve(version,build):
    import fcntl
    with (ROOT/'runs/.promotion.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        data=read()
        if semver(version)<=semver(data['promoted']):
            raise ValueError('release must advance')
        pending=data.setdefault('candidates',{})
        number=1
        while (name:=f'{version}-rc.{number}') in pending or name in data['rejected']:
            number+=1
        pending[name]=dict(build=build,parent=data['promoted'],status='unverified')
        tmp=REGISTRY.with_suffix('.tmp')
        tmp.write_text(json.dumps(data,indent=2)+'\n')
        os.replace(tmp,REGISTRY)
        return name

# ------------------------=
# FUNC: reject
# DESC: Quarantine failed candidates without changing the current release or its optimizer.
# ------------------=
def reject(name,reason):
    import fcntl
    with (ROOT/'runs/.promotion.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        data=read()
        candidate=data['candidates'].pop(name)
        data['rejected'][name]=dict(build=candidate['build'],parent=candidate['parent'],reason=reason)
        tmp=REGISTRY.with_suffix('.tmp')
        tmp.write_text(json.dumps(data,indent=2)+'\n')
        os.replace(tmp,REGISTRY)

# ------------------------=
# FUNC: index_gain
# DESC: Recompute every paired decision against frozen respondent norms and the published parent.
# ------------------=
def index_gain(parent,report,version='0.9.0'):
    from matched import panel,score,digest
    tasks,norms=panel()
    semver(version)
    path=ROOT/'bench/results/releases'/version/'assessment.json'
    if digest(path)!=parent['evidence_sha256']:
        raise ValueError('unverified reference for index gain')
    baseline=read(path)['forms'][0]['after']
    for trial in report['forms']:
        for mode in ('unassisted','assisted','augmented'):
            before,after=[trial[k][mode]['human'] for k in ('before','after')]
            if before!=baseline[mode]['human']:
                raise ValueError('changed parent decisions')
            for arm in (before,after):
                if score(tasks,norms,arm['decisions'])!=arm['scores']:
                    raise ValueError('unverified reference score')
            first,last=[arm['scores']['total']['norm_score'] for arm in (before,after)]
            if last is None or round(last-first,2)<10 or any(after['scores'][k]['constant_response'] for k in 'VRM'):
                raise ValueError('minimum ten-point index gain not met')

# ------------------------=
# FUNC: validate
# DESC: A tie, a failed guard, reused version, stale parent, or incomplete assessment blocks replacement.
# ------------------=
def validate(data,version,entry,report):
    parent = data['versions'][data['promoted']]
    if version in data['versions'] or semver(version)<=semver(data['promoted']):
        raise ValueError('release must advance')
    if entry['parent']!=data['promoted'] or report['frozen']!=[parent['model'],parent['bank'],entry['model'],entry['bank']]:
        raise ValueError('stale or mismatched release')
    forms = report['forms']
    if any(row[side].get('experimental') for row in forms for side in ('before','after')):
        raise ValueError('experimental readers cannot promote native checkpoints')
    if len(forms)!=4 or len({v['form'] for v in forms})!=4:
        raise ValueError('missing independent trials')
    eligible=('fluid','concept','similarity','digits','ordered','rotation')
    if semver(version)>=(0,7,0):
        if 'composition' not in report or 'weight_control' not in report:
            raise ValueError('missing reasoning or weight control')
        from reason_transfer import validate_control, FORM
        if semver(version)>=(0,8,0):
            if 'concepts' not in report or 'concepts' not in report['bank']:
                raise ValueError('missing concept evidence')
            bank=report['bank']
            if (len(bank['concepts']['routes'])!=3 or bank['sha256']!=entry['bank']
                or bank['backbone_sha256']!=entry['model'] or bank['optimizer_sha256']!=entry['optimizer']
                or bank['parent_sha256']!=parent['bank'] or bank['device']!='cpu'):
                raise ValueError('unmatched concept training')
            import concept_transfer
            if semver(version)>=(0,9,0):
                import fluid_transfer
                if 'contrasts' not in report or len(report['contrasts'].get('native',[]))!=6:
                    raise ValueError('missing ordinary language checks')
                if ('fluid_transfer' not in report or len(bank.get('fluid',{}).get('routes',[]))!=3
                    or set(bank['fluid']['routes']) & set(bank['concepts']['routes']+bank['expert']['routes']+[bank['route']])):
                    raise ValueError('missing or conflicting fluid experts')
                if semver(version)>=(0,10,0):
                    import structure_transfer
                    routes=bank.get('structure',{}).get('routes',[])
                    if ('structure_transfer' not in report or len(routes)!=1 or
                        set(routes)&set(bank['fluid']['routes']+bank['concepts']['routes']+bank['expert']['routes']+[bank['route']])):
                        raise ValueError('missing or conflicting structure expert')
                    index_gain(parent,report,data['promoted'])
                    if semver(version)>=(0,11,0):
                        import path_transfer
                        walk=bank.get('walk',{}).get('routes',[])
                        if ('path_transfer' not in report or len(walk)!=1 or
                            set(walk)&set(routes+bank['fluid']['routes']+bank['concepts']['routes']+bank['expert']['routes']+[bank['route']])):
                            raise ValueError('missing or conflicting walk expert')
                        validate_control(report,parent,path_transfer)
                        eligible+=tuple(path_transfer.FORM)
                    else:
                        validate_control(report,parent,structure_transfer)
                    eligible+=tuple(structure_transfer.FORM)
                else:
                    validate_control(report,parent,fluid_transfer)
                eligible+=tuple(fluid_transfer.FORM)
            else:
                validate_control(report,parent,concept_transfer)
            eligible+=tuple(concept_transfer.FORM)
        else:
            validate_control(report,parent)
        eligible+=tuple(FORM)
    if semver(version)>=(0,6,0):
        if 'geometry' not in report:
            raise ValueError('missing geometric and verbal comparisons')
        eligible+=('silhouette','folding','paraphrase','ordering')
    if semver(version)>=(0,5,0):
        if 'induction' not in report:
            raise ValueError('missing induction forms')
        eligible+=('semantics','abstract','handwriting')
    if semver(version)>=(0,4,0):
        if 'depth' not in report:
            raise ValueError('missing expanded forms')
        from depth import validate_depth
        validate_depth(report)
        eligible+=('verbal','solid')
    for row in forms:
        check = row['gate']
        gains = check['changes']['unassisted']
        if (not check['passed'] or check['regressions'] or not check['improved']
            or min(gains.values())<0 or max(gains[k] for k in eligible)<4):
            raise ValueError('no replicated cognitive gain')
    perf = report['generation']
    old,new = perf['elapsed_ms']
    if not perf['passed'] or perf['regressions'] or not 0<new<=old:
        raise ValueError('native output or performance regression')

# ------------------------=
# FUNC: publish
# DESC: Serialize promotion and change the active pointer atomically after a live paired assessment.
# ------------------=
def publish(version,entry,report):
    import fcntl
    with (ROOT/'runs/.promotion.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        data = read()
        validate(data,version,entry,report)
        reserved=data['candidates'][entry['candidate']]
        if reserved['build']!=entry['build'] or reserved['parent']!=data['promoted']:
            raise ValueError('stale assessment')
        reserved['status']='promoted'
        bank,model = paths(entry)
        for file,key in [(bank/'core.bin','bank'),(run_file(model),'model'),(bank/'state.pt','optimizer')]:
            if hashlib.sha256(file.read_bytes()).hexdigest()!=entry[key]:
                raise ValueError('modified artifact')
        proof = ROOT/'bench/results/releases'/version
        proof.mkdir(parents=True,exist_ok=False)
        payload = json.dumps(report,sort_keys=True,allow_nan=False,separators=(',',':')).encode()+b'\n'
        (proof/'assessment.json').write_bytes(payload)
        entry['evidence_sha256']=hashlib.sha256(payload).hexdigest()
        data['versions'][version]=entry
        data['promoted']=version
        tmp=REGISTRY.with_suffix('.tmp')
        tmp.write_text(json.dumps(data,indent=2)+'\n')
        os.replace(tmp,REGISTRY)

if __name__=='__main__':
    data = read()
    if sys.argv[1:]==["list"]:
        print(json.dumps(data,indent=2))
    else:
        version = data['promoted']
        args = sys.argv[1:]
        if args[:1]==["--promoted"]:
            args=args[1:]
        if args[:1]==['--version']:
            version,args = args[1],args[2:]
        record = data['versions'][version]
        bank,model = paths(record)
        os.environ.update(ARIAES_RECALL_MODEL=str(run_file(model)),ARIAES_RECALL_BANK=str(bank/'core.bin'),
                          ARIAES_RECALL_SHA256=record['bank'])
        os.execv(ROOT.parent/'build/cargo/release/ariaes',['ariaes','--recall',*args])
