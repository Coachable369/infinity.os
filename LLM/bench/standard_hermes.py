"""Independent, local Hermes probes. No keys enter prefill or the interactive coding worker."""
import json
import math
import os
import struct
import subprocess
import time
from form import LOCK, locked
from human_data import ROOT

# ------------------------=
# FUNC: pick
# DESC: Reject invalid outputs and ties instead of silently assigning the first label.
# ------------------=
def pick(row):
    if not all(map(math.isfinite,row)):
        raise ValueError('nonfinite logits')
    return row.index(max(row)) if row.count(max(row))==1 else -1

# ------------------------=
# FUNC: timed
# DESC: Issue one trial at a time after practice, with no credit after the wall-clock cutoff.
# ------------------=
def timed(command,sheet):
    from selectors import DefaultSelector, EVENT_READ
    policy = sheet['policy']
    answers,ns = [],[]
    with subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,bufsize=0) as worker, DefaultSelector() as poll:
        poll.register(worker.stdout,EVENT_READ)
        try:
            warm = policy['warmup']
            until = time.monotonic()+120
            for i,(q,_) in enumerate(sheet['speed']):
                if i==warm:
                    begin = time.perf_counter_ns()
                    until = time.monotonic()+policy['seconds']
                if time.monotonic()>=until:
                    break
                worker.stdin.write((q+'\n').encode())
                buf = b''
                while len(buf)<36 and poll.select(max(0,until-time.monotonic())):
                    block = worker.stdout.read(36-len(buf))
                    if not block:
                        raise RuntimeError('worker exited')
                    buf += block
                if time.monotonic()>until or len(buf)!=36:
                    if i<warm:
                        raise TimeoutError('practice')
                    break
                decision = pick(list(struct.unpack('<9f',buf)))
                if i>=warm and time.monotonic()<=until:
                    answers.append(decision)
                    ns.append(time.perf_counter_ns()-begin)
        finally:
            worker.terminate()
    return dict(predictions=answers,elapsed_ns=ns)

if __name__=='__main__':
    from hermes_matrix import forward,NATIVE
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    sheet = locked(folder/'images')
    print(folder,flush=True)
    out = dict(form=LOCK,build=folder.name)
    out['speed'] = timed([NATIVE,'coding'],sheet)
    print('coding',len(out['speed']['predictions']),flush=True)
    (folder/'coding.json').write_text(json.dumps(out))
    out['items'] = [pick(row[:2]) for row in forward([q for _,q,_ in sheet['items']])]
    (folder/'partial.json').write_text(json.dumps(out))
    from memory_cpu import recall
    out['memory'] = recall([(s,d,qs) for s,d,qs,_ in sheet['memory']])
    (folder/'hermes.json').write_text(json.dumps(out,indent=2)+'\n')
