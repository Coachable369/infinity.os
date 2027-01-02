"""Install the reviewed CPU reader without changing the native model or guarded profile."""
import fcntl
import os
import tempfile
from pathlib import Path

from qa27_history import paired_index, folder, read, digest, require, ROOT
from reader_release import resolve, assets, REGISTRY, RELEASES
from versions import REGISTRY as NATIVE, semver
from acf.graph import canonical
from matched import panel, score
from pose_release import VERSION, PARENT, BINARY, sources
from dam_verify import verify
from dam_study import DEST
from reader_dispatch import check_workers

REPLAY = 'fc637fc33bdf267284a23aa1319f54d7b96e5468370e0b32c990f25e2f7977f3'
CONTROLS = 'aae3e0b221cef4f2848c22d7c2d9c8b6c91bbd68bea9d70fffcf41bb3b6187e7'
HISTORY = 'b6e1956ec077d5f47d20b8acebd7a737ffa36ef3776e0900980f1ff8bbb56e40'


# ------------------------=
# FUNC: evidence
# DESC: Recount every published decision and verify the matched performance and no-loss gates.
# ------------------=
def evidence():
    base,prior=resolve(PARENT)
    check_workers()
    require(verify()['verified'] and prior['native_registry']==digest(NATIVE))
    src=folder(79490)
    require(digest(src/'scores.json')==REPLAY and digest(src/'controls.json')==CONTROLS)
    require(digest(folder(79153)/'regression.json')==HISTORY)
    perf=read(folder(79153)/'regression.json')['report']
    require(perf['performance'] and perf['gain'] and not perf['losses'])
    require(perf['seconds']<=6.08 and perf['rate']>=659 and perf['median']<=303 and perf['p95']<=330)
    controls=read(src/'controls.json')
    require(controls['worker']==perf['worker']==digest(BINARY))
    require(all(controls[k]==prior[k] for k in ('mixed','actions','transfer','programs')))
    require(digest(DEST/'guarded-replay.json')==prior['controls'])
    old=ROOT/'runs'/prior['build']/'scores.json'
    require(digest(old)==prior['replay'] and digest(base/'training.json')==prior['profile'])
    current=read(src/'scores.json')
    require(current['reader']==digest(ROOT/'pose_reader.py') and len(current['forms'])==4)
    tasks,norms=panel()
    for f,g,indices in zip(read(old)['forms'],current['forms'],controls['indices'],strict=True):
        require(f['form']==g['form'] and g['gate']['passed'] and g['gate']['improved'] and not g['gate']['regressions'])
        for key in ('unassisted','assisted','augmented'):
            a,b=[r['after'][key]['human'] for r in (f,g)]
            require(score(tasks,norms,b['decisions'])==b['scores'])
            diff=paired_index(tasks,a,b)
            require(not diff['losses'] and diff['points']>=5 and indices[key]==b['scores']['total']['norm_score'])
    return dict(prior,**controls,version=VERSION,parent=PARENT,assets=assets(),sources=sources(),
                build=src.name,replay=REPLAY,history=HISTORY,release_controls=CONTROLS,
                index_gate=5,reference=b['scores']['total'],human_iq=None),base


# ------------------------=
# FUNC: publish
# DESC: Install the immutable version before atomically advancing the assisted reader selector.
# ------------------=
def publish():
    with (ROOT/'runs/.promotion.lock').open('a') as mutex:
        fcntl.flock(mutex,fcntl.LOCK_EX)
        registry=read(REGISTRY)
        require(registry['promoted']==PARENT and VERSION not in registry['versions'] and semver(VERSION)>semver(PARENT))
        report,base=evidence()
        target=RELEASES/VERSION
        with tempfile.TemporaryDirectory(dir=RELEASES) as tmp:
            p=Path(tmp)
            (p/'training.json').write_bytes((base/'training.json').read_bytes())
            require(digest(p/'training.json')==report['profile'])
            (p/'release.json').write_bytes(canonical(report)+b'\n')
            require(not target.exists() and registry==read(REGISTRY) and sources()==report['sources'])
            os.rename(p,target)
        registry['versions'][VERSION]=dict(base=report['base'],sha256=digest(target/'release.json'))
        registry['promoted']=VERSION
        with tempfile.NamedTemporaryFile(dir=REGISTRY.parent,delete=False) as f:
            f.write(canonical(registry)+b'\n')
            f.flush()
            os.fsync(f.fileno())
        os.replace(f.name,REGISTRY)
        require(resolve()[1]==report)
        print(VERSION,report['indices'][0],digest(REGISTRY))


if __name__=='__main__':
    publish()
