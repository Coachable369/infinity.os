"""Compare native runtimes under identical weights, with exact per-prompt float equality."""
from archive_paths import run_file
import json
import os
import statistics
import struct
import subprocess
import time
from standard import ROOT, BIN, panel, digest, read
from human_hermes import fingerprint
from versions import paths

# ------------------------=
# FUNC: resident
# DESC: Exclude one warmup, then capture every decision and elapsed wall time on a resident worker.
# ------------------=
def resident(binary,entry,prompts,mode='binary'):
    bank,model = paths(entry)
    if digest(run_file(model))!=entry['model']:
        raise ValueError('model drift')
    values,times = [],[]
    with subprocess.Popen([binary,run_file(model),bank/'core.bin',entry['bank'],mode],
                          stdin=subprocess.PIPE,stdout=subprocess.PIPE) as p:
        for prompt in [prompts[0],*prompts]:
            t = time.monotonic_ns()
            p.stdin.write((prompt+'\n').encode())
            p.stdin.flush()
            margin = struct.unpack('<f',p.stdout.read(4))[0]
            times.append(time.monotonic_ns()-t)
            values.append(margin)
        p.stdin.close()
        if p.wait():
            raise ValueError('failed inference')
    return dict(binary=digest(binary),model=entry['model'],margins=values[1:],ns=times[1:],
                median_ms=statistics.median(times[1:])/1e6,p95_ms=sorted(times[1:])[-3]/1e6)

if __name__=='__main__':
    entries = read(ROOT/'artifacts/versions.json')['versions']
    prompts = [p for t in panel()[0] if t.section=='R' for p in t.prompts]
    prior = read(ROOT/'bench/results/releases/0.11.0/latency.json')
    if fingerprint(prompts)!=prior['prompts'] or len(prompts)!=48:
        raise ValueError('changed visual stimuli')
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,flush=True)
    results = dict(prompts=prior['prompts'],build=folder.name,trials={})
    for name,version,binary in [('0.10.0','0.10.0',BIN/'assess'),('0.11.0','0.11.0',ROOT.parent/'build/ariaes/assess-011'),
                                ('optimized','0.11.0',BIN/'assess')]:
        row = resident(binary,entries[version],prompts)
        results['trials'][name]=row
        print(name,row['median_ms'],row['p95_ms'],flush=True)
    (folder/'visual.json').write_text(json.dumps(results,indent=2,allow_nan=False)+'\n')
    a,b = [results['trials'][v] for v in ('0.11.0','optimized')]
    if a['margins']!=b['margins'] or a['median_ms']<=b['median_ms'] or a['p95_ms']<=b['p95_ms']:
        raise ValueError('visual regression')
