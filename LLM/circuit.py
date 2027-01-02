"""Experimental CPU routing over the installed local Ariaes checkpoint. No checkpoint writes."""
from bench.archive_paths import run_file
import json
import math
from pathlib import Path
import re
import struct
import subprocess
import sys
from versions import ROOT,read,paths

ROUTES=[(limit,relation) for limit in ('exactly','at most') for relation in ('rank order','contour')]

# ------------------------=
# FUNC: features
# DESC: Represent the user's task description without labels, vertex names or proposed answers.
# ------------------=
def features(request):
    words=re.findall('[a-z]+',request.lower())
    distinct=sorted(set(words))
    return set(words+[" ".join(pair) for pair in zip(words,words[1:])]+[a+"+"+b for i,a in enumerate(distinct) for b in distinct[i+1:]])

# ------------------------=
# FUNC: choose
# DESC: Predict utility for each composition from its measured training outcomes and decline unsupported cues.
# ------------------=
def choose(policy,request):
    if len(request)>512: raise ValueError("instruction too long")
    terms=sorted(features(request)&policy['weights'].keys())
    weights=policy['weights']
    scores=[math.fsum(weights[t][i] for t in terms) for i in range(len(ROUTES))]
    best,second=sorted(range(len(scores)),key=scores.__getitem__,reverse=True)[:2]
    # Cumulative reachability is monotone, so matching adjacent signs also guarantees equal ranks.
    equivalent=best>=2 and second>=2 and scores[best]-max(scores[:2])>=0.05
    if not equivalent and scores[best]-scores[second]<0.05:
        raise ValueError('ambiguous specialist request')
    return best

# ------------------------=
# FUNC: worker
# DESC: Keep a single verified CPU model resident across an entire sequence of specialist calls.
# ------------------=
def worker(entry):
    bank,model=paths(entry)
    return subprocess.Popen([ROOT.parent/'build/cargo/release/assess',run_file(model),bank/'core.bin',
                             entry['bank'],'binary'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)

# ------------------------=
# FUNC: binary
# DESC: Transfer a bounded batch to the native engine and return typed decisions without reading generated prose.
# ------------------=
def binary(proc,prompts):
    payload=''.join(q+'? A) Yes B) No. Answer A or B.\n' for q in prompts).encode()
    if len(payload)>12288 or any('\n' in q for q in prompts):
        raise ValueError('oversized request')
    proc.stdin.write(payload)
    proc.stdin.flush()
    margins=struct.unpack('<'+'f'*len(prompts),proc.stdout.read(len(prompts)*4))
    if not all(math.isfinite(m) and m!=0 for m in margins):
        raise ValueError('specialist abstained')
    return [m>0 for m in margins]

# ------------------------=
# FUNC: transfer
# DESC: Pass per-hop frontier sizes from the trained walk route to the trained relation route.
# ------------------=
def transfer(proc,edges,start,reference,routes):
    if (not 2<=len(reference)<=16 or not all(type(v)==int and 0<=v<=26 for v in reference)
            or not re.fullmatch('[A-Z]',start) or not edges or len(edges)>60
            or not all(re.fullmatch('[A-Z]>[A-Z]',e) for e in edges)):
        raise ValueError('invalid graph or series')
    vertices=sorted({start}|{x for e in edges for x in (e[0],e[-1])})
    support={}
    outputs=[]
    for idx in routes:
        limit,relation=ROUTES[idx]
        if limit not in support:
            series=[]
            for hop in range(1,len(reference)+1):
                qs=[f'Links: {",".join(edges)}. Can I reach {v} from {start} in {limit} {hop} steps' for v in vertices]
                series.append(sum(binary(proc,qs)))
            support[limit]=series
        a,b=[','.join(map(str,s)) for s in (support[limit],reference)]
        decision=binary(proc,[f'Do {a} and {b} have the same {relation}'])[0]
        outputs.append(dict(chain=idx,frontiers=support[limit],decision=decision))
    return outputs

if __name__=='__main__':
    policy=read(Path(sys.argv[1]))
    entry=read()['versions'][policy['version']]
    if entry['bank']!=policy['bank'] or policy['routes']!=list(map(list,ROUTES)):
        raise ValueError('incompatible policy')
    with worker(entry) as proc:
        try:
            for line in sys.stdin:
                task=json.loads(line)
                route=choose(policy,task.pop('request'))
                print(json.dumps(transfer(proc,**task,routes=[route])[0]),flush=True)
        finally:
            proc.stdin.close()
