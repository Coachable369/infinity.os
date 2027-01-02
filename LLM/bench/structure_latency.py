"""Measure resident request time for the slower inverse graphics path, including pipe round trip."""
from archive_paths import run_file
import json
import os
import statistics
import struct
import subprocess
import time
from standard import ROOT, BIN, panel, read, digest
from versions import paths
from human_hermes import fingerprint

# ------------------------=
# FUNC: measure_views
# DESC: Warm each native process once and collect latency and decision margins for every shaded pair.
# ------------------=
def measure_views(version_id='0.10.0'):
    release=ROOT/'bench/results/releases'/version_id
    ref=read(release/'comparison.json')['models']
    models=read(ROOT/'artifacts/versions.json')['versions']
    prompts=[p for t in panel()[0] if t.section=='R' for p in t.prompts]
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    result=dict(build=folder.name,device='cpu',prompts=fingerprint(prompts),trials={})
    parent=models[version_id]['parent']
    for version,source in [(parent,parent),(version_id,'candidate')]:
        entry=models[version]
        bank,model=paths(entry)
        if digest(run_file(model))!=entry['model'] or ref[source]['build']!=entry['build']:
            raise ValueError('changed version')
        times=[]
        values=[]
        with subprocess.Popen([BIN/'assess',run_file(model),bank/'core.bin',entry['bank'],'binary'],
                              stdin=subprocess.PIPE,stdout=subprocess.PIPE) as proc:
            for q in [prompts[0],*prompts]:
                start=time.monotonic_ns()
                proc.stdin.write((q+'\n').encode())
                proc.stdin.flush()
                values.append(struct.unpack('<f',proc.stdout.read(4))[0])
                times.append(time.monotonic_ns()-start)
            proc.stdin.close()
            if proc.wait()!=0:
                raise ValueError('failed inference')
        times=times[1:]
        if sum((v>0)<<i for i,v in enumerate(values[1:]))!=sum(
            choice<<(8*j) for j,choice in enumerate(ref[source]['human']['decisions'][5:11])):
            raise ValueError('changed predictions')
        result['trials'][version]=dict(ns=times,median_ms=statistics.median(times)/1e6,max_ms=max(times)/1e6)
        print(version,statistics.median(times)/1e6,max(times)/1e6)
    (folder/'latency.json').write_text(json.dumps(result,indent=2)+'\n')
    print(folder)

if __name__=='__main__':
    import sys
    measure_views(*sys.argv[1:])
