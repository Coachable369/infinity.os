"""Paired, order-balanced CPU runs. No access to a user profile or network."""
import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import time
import statistics
import sys

ROOT=Path(__file__).resolve().parents[1]
PROMPTS=[
    "How can I get to my files?",
    "What do I type to view memory usage?",
    "How do I stop generating an image?",
    "What is a loop?",
    "Write a Python function to multiply two numbers.",
    "What is 7 times 8?",
    "I had a tough day. Can we talk?",
    "If a box has three red pens and two blue pens, how many pens are there?",
]

# ------------------------=
# FUNC: configure
# DESC: Pass a trusted checkpoint path and its expected digest to the native loader.
# ------------------=
def configure(folder):
    os.environ['ARIAES_CORE']=str(folder/'core.bin')
    os.environ['ARIAES_SHA256']=json.loads((folder/'training.json').read_text())['sha256']

# ------------------------=
# FUNC: run
# DESC: Capture framed native measurements and per-child peak RSS for one pass.
# ------------------=
def run(engine, prompts, folder, index):
    binary=ROOT.parent/'build/cargo/release/ariaes-compare'
    start=time.monotonic()
    proc=subprocess.Popen([binary,engine],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    rows=[]
    try:
        for prompt in prompts:
            proc.stdin.write((prompt+'\n').encode())
            proc.stdin.flush()
            first,elapsed,count,done,size=struct.unpack('<5Q',proc.stdout.read(40))
            assert size<=65536
            data=proc.stdout.read(size)
            assert len(data)==size
            row=dict(prompt=prompt,first_ms=first/1e6 if first else None,elapsed_ms=elapsed/1e6,
                tokens=count,complete=bool(done),bytes=size,reply=data.decode(errors='replace'))
            rows.append(row)
            print(engine,index,len(rows),round(elapsed/1e6,2),count,bool(done),flush=True)
        proc.stdin.close()
        _,status,usage=os.wait4(proc.pid,0)
        proc.returncode=os.waitstatus_to_exitcode(status)
        assert proc.returncode==0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    record=dict(engine=engine,round=index,rows=rows,wall_s=time.monotonic()-start,
                rss_bytes=usage.ru_maxrss*(1 if sys.platform=='darwin' else 1024))
    (folder/f'{engine}-{index}.json').write_text(json.dumps(record,indent=2)+'\n')
    return record

# ------------------------=
# FUNC: main
# DESC: Build the engines once, rotate order and retain raw measurements for semantic review.
# ------------------=
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--baseline',action='store_true')
    p.add_argument('--core',type=Path,help='directory with core.bin and training.json')
    p.add_argument('--rounds',type=int,default=3)
    args=p.parse_args()
    if not args.baseline:
        if not args.core: p.error('specify --core RUN_DIRECTORY or --baseline')
        configure(args.core)
    if args.rounds<1: p.error('positive rounds required')
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    subprocess.run(['cargo','build','--offline','--release','--manifest-path','LLM/bench/Cargo.toml'],check=True)
    engines=['small','hermes'] if args.baseline else ['small','core','hermes']
    records=[]
    for i in range(args.rounds):
        for engine in engines[i%len(engines):]+engines[:i%len(engines)]:
            records.append(run(engine,PROMPTS,folder,i))
    summary={}
    for engine in engines:
        runs=[r for r in records if r['engine']==engine]
        rows=[row for r in runs for row in r['rows']]
        first=[r['first_ms'] for r in rows if r['first_ms'] is not None]
        summary[engine]=dict(first_ms=statistics.median(first) if first else None,
            elapsed_ms=statistics.median(r['elapsed_ms'] for r in rows),
            complete=sum(r['complete'] for r in rows),requests=len(rows),
            peak_rss=max(r['rss_bytes'] for r in runs),tokens=sum(r['tokens'] for r in rows))
    summary['build']=folder.name
    if not args.baseline:
        summary['core_sha256']=os.environ['ARIAES_SHA256']
    print(folder,summary)
    (folder/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')

if __name__=='__main__':
    main()
