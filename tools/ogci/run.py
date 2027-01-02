"""Portable keyless OGCI CPU runner. Use the same ordered prompts with every adapter."""
import argparse
import json
import math
import os
from pathlib import Path
import resource
import secrets
import statistics
import subprocess
import sys
import tempfile
import time
from bank import digest

ROOT=Path(__file__).resolve().parents[2]

# ------------------------=
# FUNC: clock
# DESC: Include reaped workers in full-run CPU, never add independent peak RSS values.
# ------------------=
def clock():
    c=resource.getrusage(resource.RUSAGE_CHILDREN)
    return time.process_time()+c.ru_utime+c.ru_stime,time.monotonic()

# ------------------------=
# FUNC: grouped
# DESC: Limit batches and isolate all open responses for independent greedy generation.
# ------------------=
def grouped(samples,width):
    pos=0
    while pos<len(samples):
        end=pos+1
        if not samples[pos][1]:
            while end<min(pos+width,len(samples)) and not samples[end][1] and (width>32 or sum(len(q.encode()) for q,n in samples[pos:end+1])<=5200):
                end+=1
        yield samples[pos:end]
        pos=end

# ------------------------=
# FUNC: ariaes
# DESC: Use the registered reader, then the actual AMHR runtime with a disposable profile.
# ------------------=
def ariaes(samples,out,mode,stats):
    sys.path.insert(0,str(ROOT/'LLM/bench'))
    from qa23_history import Reconsider,instance,reader,models,Store,RIGHTS
    with tempfile.TemporaryDirectory(dir=out) as work:
        db=Store(work,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        r=None
        try:
            parent=reader(db,base).parent
            stats.update(parameters_core=500058496,storage_data=377213097,reviewed=0,activations=0,cycles=0)
            if mode in ('semantic','semantic-literal'):
                from semantic_reader import SemanticReader
                r=SemanticReader(parent,models(),db,literal_roles=mode=='semantic-literal')
                stats['storage_data']+=(ROOT/'LLM/semantics.json').stat().st_size
                stats['semantic']={'decisions':{},'proofs':{},'learned_proofs':0}
            else:
                r=Reconsider(parent,models(),db,interpreter=mode)
            for group in grouped(samples,16384):
                t=time.monotonic()
                if group[0][1]:
                    r.respond('/reset')
                    reply=r.respond(group[0][0])
                    answers=[str(reply.get('reply',''))]
                else:
                    answers=list(map(float,r.batch([q for q,n in group])))
                    for trace in r.traces:
                        if 'semantic' in stats:
                            detail=trace['semantic']
                            counts=stats['semantic']
                            reason=detail['reason']
                            counts['decisions'][reason]=counts['decisions'].get(reason,0)+1
                            if reason=='proved':
                                kind=detail['kind']
                                counts['proofs'][kind]=counts['proofs'].get(kind,0)+1
                                counts['learned_proofs']+=int(any(src=='learned' for _,_,src in detail['evidence']))
                        a=trace['amhr']
                        stats['activations']+=len(a.get('specialists',()))
                        stats['reviewed']+=int(bool(a.get('specialists')))
                        stats['cycles']+=a.get('cycles',0)
                yield answers,time.monotonic()-t,0,0
        finally:
            if r:
                r.close()
            base.close()
            db.close()

# ------------------------=
# FUNC: local
# DESC: Feed only messages and decoding budgets to a reusable local CPU GGUF subprocess.
# ------------------=
def local(samples,args,stats):
    cmd=[str(args.cpu),str(args.gguf),str(args.threads)]
    stats.update(gguf=args.gguf.name,weight_bytes=args.gguf.stat().st_size,threads=args.threads,
                 executable_bytes=args.cpu.stat().st_size,executable_sha256=digest(args.cpu))
    proc=subprocess.Popen(cmd,text=True,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    try:
        head=proc.stdout.readline().split()
        if len(head)!=2:
            raise RuntimeError('model failed to load')
        stats['parameters'],stats['tensor_bytes']=map(int,head)
        for group in grouped(samples,args.width):
            t=time.monotonic()
            proc.stdin.write(str(len(group))+'\n')
            for q,n in group:
                proc.stdin.write(str(n)+'\t'+q+'\n')
            proc.stdin.flush()
            answers=[]
            prompt=generated=0
            for q,n in group:
                row=proc.stdout.readline().rstrip('\n').split(' ',2)
                if len(row)!=3:
                    raise RuntimeError('truncated reader response')
                prompt+=int(row[0])
                generated+=int(row[1])
                answers.append(bytes.fromhex(row[2]).decode(errors='replace') if n else float(row[2]))
            yield answers,time.monotonic()-t,prompt,generated
    finally:
        proc.stdin.close()
        status=proc.wait()
        if status:
            raise RuntimeError('CPU decoder status '+str(status))

# ------------------------=
# FUNC: run
# DESC: Seal predictions and resource counters separately from all scoring logic.
# ------------------=
def run(args):
    folder=args.output.parent
    if args.output.exists():
        raise FileExistsError(args.output)
    pin=digest(args.inputs)
    samples=json.loads(args.inputs.read_text())
    if not samples or any(not isinstance(q,str) or any(v in q for v in '\r\n\x00') or type(n)!=int or not 0<=n<=128 for q,n in samples):
        raise ValueError('invalid messages')
    if not 1<=args.width<=32 or not 1<=args.threads<=16:
        raise ValueError('budget out of range')
    stats=dict(runner=digest(Path(__file__)),mode=args.ariaes or 'gguf',width=args.width if args.gguf else 16384)
    if args.gguf:
        stats['sha256']=digest(args.gguf)
    answers=[]
    durations=[]
    cpu,t=clock()
    stream=ariaes(samples,folder,args.ariaes,stats) if args.ariaes else local(samples,args,stats)
    for rows,wall,tokens,generated in stream:
        if any(type(x)==float and not math.isfinite(x) for x in rows):
            raise ValueError('invalid predictions')
        answers.extend(rows)
        durations.append([len(rows),wall,tokens,generated])
        if len(answers)%256==0:
            print(len(answers),round(time.monotonic()-t,3),flush=True)
    end,now=clock()
    if len(answers)!=len(samples) or pin!=digest(args.inputs):
        raise ValueError('incomplete run')
    stats.update(cpu=end-cpu,wall=now-t,main_maxrss=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                 worker_maxrss=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
                 input_tokens=sum(r[2] for r in durations),generated=sum(r[3] for r in durations),
                 decode_including_prefill_s=sum(r[1] for r in durations if r[3]))
    with args.output.open('x') as f:
        json.dump(dict(model=args.name,inputs=pin,predictions=answers,batches=durations,resources=stats),f,allow_nan=False)
    print(stats,flush=True)

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('inputs',type=Path)
    p.add_argument('output',type=Path)
    p.add_argument('name')
    choice=p.add_mutually_exclusive_group(required=True)
    choice.add_argument('--gguf',type=Path)
    choice.add_argument('--ariaes',choices=['learned','fixed','overlap','literal','semantic','semantic-literal'])
    p.add_argument('--threads',type=int,default=4)
    p.add_argument('--width',type=int,default=16)
    p.add_argument('--cpu',type=Path,default=ROOT/'build/ariaes/ogci/cpu')
    run(p.parse_args())
