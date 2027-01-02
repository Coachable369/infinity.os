"""Read-only audit infrastructure. Outputs belong only to new private run directories."""
from archive_paths import run_file
import os
import sys
import time
import json
import shutil
import resource
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT))
from reader_release import resolve,load,digest
from release_compat import current_pins
from versions import REGISTRY,paths,read
from acf.graph import canonical
from acf.native import MODEL
from dam import PAIR
from guarded import Guarded
from dam_study import DEST
from reader_release import security_pins


# ------------------------=
# FUNC: output
# DESC: Refuse to overwrite an earlier run or consume the reserved free disk space.
# ------------------=
def output():
    out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    if shutil.disk_usage(ROOT).free<512*1024**2:
        raise OSError('disk reserve')
    out.mkdir(mode=0o700)
    print(out,flush=True)
    return out


# ------------------------=
# FUNC: save
# DESC: Store a unique aggregate result below the current build identity.
# ------------------=
def save(out,name,record):
    with (out/(name+'.json')).open('xb') as f:
        f.write(canonical(record)+b'\n')


# ------------------------=
# FUNC: require
# DESC: Fail on setup or data integrity failures independently of model result quality.
# ------------------=
def require(value):
    if not value:
        raise ValueError('audit protocol violated')


# ------------------------=
# FUNC: instance
# DESC: Replay the original signed guarded profile independently of subsequent reader releases.
# ------------------=
def instance():
    folder,release = resolve('0.12.0')
    return load(folder/'training.json',release['profile'])


# ------------------------=
# FUNC: identities
# DESC: Capture on-disk inputs including native bridges, model binaries, optimizer state and release evidence.
# ------------------=
def identities():
    base = read()
    bank,model = paths(MODEL)
    folder,release = resolve('0.12.0')
    require(base['promoted']=='0.11.0' and release['version']=='0.12.0')
    pins = {bank/'core.bin':PAIR[1],run_file(model):PAIR[0],bank/'state.pt':MODEL['optimizer'],
            folder/'training.json':release['profile'],REGISTRY:release['native_registry'],
            ROOT.parent/'model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf':read(DEST/'panel.json')['hermes']}
    for file,pin in read(ROOT/'bench/results/acf/recheck.json')['files_sha'].items():
        pins[ROOT.parent/file] = pin
    for file,pin in security_pins(read(DEST/'panel.json')['files_sha']).items():
        pins[ROOT/file] = pin
    original = {str(file.relative_to(ROOT.parent)):pin for file,pin in pins.items()}
    for name,pin in current_pins(original,'LLM/').items():
        if digest(ROOT.parent/name)!=pin:
            raise ValueError(name)
    return original


if __name__=='__main__':
    out = output()
    ids = identities()
    engine = instance()
    try:
        from acf.engine import Goal
        from pathways import Problem
        from collections import Counter
        from unittest.mock import patch
        import torch
        questions = ['It rained. Which is the more likely effect? A) The road was wet. B) The road got drier. Answer A or B.',
                     'Links: a42>b42, b42>c42. Avoid: z42. From a42 which is reachable? A) c42 B) d42 Answer A or B.']
        task = Problem('math',('scale','difference'),(((4,5,2),(7,9,3)),((9,2,5),(17,3,9))),(10,9,8),2)
        results = {}
        with patch.object(engine.native,'apply',wraps=engine.native.apply) as apply, \
             patch.object(engine.index,'query',wraps=engine.index.query) as lookup, \
             patch.object(engine.fabric.maps,'project',wraps=engine.fabric.maps.project) as project:
            for name,call in [('choice',lambda:engine.batch(questions[:1])),('proof',lambda:engine.batch(questions[1:])),
                              ('program',lambda:engine.reason(task)),('graph',lambda:engine.activate(
                                  Goal('balance',('weight','yellow'),'choice','physics')))]:
                apply.reset_mock()
                lookup.reset_mock()
                project.reset_mock()
                answer = call()
                results[name] = dict(applied=[x.args[0] for x in apply.call_args_list],index=lookup.call_count,
                                     projected=[x.args[0] for x in project.call_args_list],
                                     decision=answer if isinstance(answer,list) else getattr(answer,'value',getattr(answer,'index',None)))
        entry = read()['versions']
        available = {}
        for v,e in entry.items():
            try:
                b,m = paths(e)
                available[v] = (b/'core.bin').is_file() and (run_file(m)).is_file()
            except (OSError,ValueError):
                available[v] = False
        observation = dict(identities=ids,stages=results,device=str(torch.empty(1).device),available=available,
                        free=shutil.disk_usage(out).free,profile=dict(Counter(m.kind for m in engine.index.snapshot()[2])),
                        profile_rows=len(engine.index.snapshot()[2]),profile_junctions=sorted(engine.index.rows))
        save(out,'architecture',observation)
        print(results,available,observation['profile'],observation['device'])
    finally:
        engine.close()
