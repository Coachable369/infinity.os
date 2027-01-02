"""Replay identical independent scenarios and capture actual replies, timing and numeric outcomes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import statistics
import re
from quality import evaluate
import struct
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
BIN=ROOT.parent/'build/cargo/release'
CASES=Path(__file__).with_name('scenarios.json')

# ------------------------=
# FUNC: grade
# DESC: Score numerical correctness and number-only compliance separately, rejecting ambiguous results.
# ------------------=
def grade(result, expected):
    reply=result['reply'].strip()
    tail=re.split(r'=|\bis\b',reply,flags=re.I)[-1].strip()
    numbers=re.findall(r'(?<![\d.])-?\d+(?!\d|\.\d)',tail)
    result['value_pass']=result['complete'] and len(numbers)==1 and int(numbers[0])==expected
    try:
        result['numeric_pass']=result['complete'] and int(reply.removesuffix('.'))==expected
    except ValueError:
        result['numeric_pass']=False

# ------------------------=
# FUNC: run
# DESC: Measure a single resident process, with explicit resets and no cross-case conversation state.
# ------------------=
def run(mode,cases,quiet=False):
    hermes=mode=='hermes'
    command=[BIN/'ariaes-compare','hermes-chat'] if hermes else [BIN/'ariaes','--frames',mode]
    start=time.monotonic_ns()
    child=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    records=[]
    try:
        for i,case in enumerate(cases):
            for j,pair in enumerate([['/reset']]+case):
                q=pair[0]
                child.stdin.write((q+'\n').encode())
                child.stdin.flush()
                fields=5 if hermes else 8
                raw=child.stdout.read(fields*8)
                if len(raw)!=fields*8:
                    raise RuntimeError(f'{mode} terminated in scenario {i}, turn {j}')
                first,elapsed,tokens,complete,size,*extra=struct.unpack('<'+'Q'*fields,raw)
                if size>65536:
                    raise ValueError('invalid response size')
                text=child.stdout.read(size)
                if len(text)!=size:
                    raise EOFError('missing reply')
                if j==0:
                    if i==0:
                        ready=(time.monotonic_ns()-start)/1e6
                    continue
                reply=text.decode(errors='replace')
                source='hermes' if hermes else ['neural','context','memory','arithmetic','comparison','clarification','declined','code','digit','routed','relation'][extra[0]]
                result=dict(case=i,turn=j,prompt=q,reply=reply,source=source,ms=elapsed/1e6,
                            complete=bool(complete),tokens=tokens,first_ms=first/1e6 if first else None)
                if not hermes:
                    result.update(class_id=extra[1],expert_calls=extra[2])
                if len(pair)>1:
                    grade(result,pair[1])
                records.append(result)
                if not quiet:
                    print(mode,i,j,source,round(elapsed/1e6,2),flush=True)
        child.stdin.close()
        _,status,usage=os.wait4(child.pid,0)
        child.returncode=os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f'{mode} status {child.returncode}')
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        child.stdin.close()
        child.stdout.close()
    return dict(load_ms=ready,peak_bytes=usage.ru_maxrss*(1 if sys.platform=='darwin' else 1024),rows=records)

# ------------------------=
# FUNC: main
# DESC: Rotate engines and write comparable machine-readable scores alongside ungraded semantic examples.
# ------------------=
def main():
    p=argparse.ArgumentParser()
    p.add_argument('--generalization',action='store_true',help='measure tenfold error reduction on alternate question forms')
    p.add_argument('--reasoning',action='store_true',help='run delayed memory, geometry, paths and the Fermat comparison')
    p.add_argument('--human',action='store_true',help='compare against human reference samples, optionally with live --hermes')
    p.add_argument('--fetch',action='store_true',help='download missing checksum-pinned public study archives for --human')
    p.add_argument('--expanded',action='store_true',help='run 1,600 CPU trials with recorded Hermes scores or --hermes for live inference')
    p.add_argument('--faculties', action='store_true', help='record eight independent faculty groups for semantic review')
    p.add_argument('--horizon', action='store_true',help='compare CPU routing, wide decimal reasoning and delayed recall')
    p.add_argument('--transfer', action='store_true',help='compare unassisted conversation and the general checkpoint')
    p.add_argument('--paired',action='store_true',help='use the separate post-training paired questions')
    p.add_argument('--reference',help='reuse one saved Hermes transfer JSON with matching turn inputs')
    p.add_argument('--hermes',action='store_true',help='include local Hermes 3B GGUF')
    p.add_argument('--quality', action='store_true',help='also measure the Ariaes development splits, including additional challenges with --transfer')
    p.add_argument('--dense-only', action='store_true',help='skip the optional expert bank')
    p.add_argument('--rounds',type=int,default=1)
    args=p.parse_args()
    if args.rounds<1:
        p.error('positive round count required')
    if args.reference and (not (args.transfer or args.paired or args.horizon) or args.hermes or args.rounds!=1):
        p.error('--reference requires one transfer round without --hermes')
    if args.generalization:
        if args.fetch or args.reasoning or args.human or args.expanded or args.faculties or args.horizon or args.transfer or args.paired or args.rounds!=1 or args.quality or args.dense_only or args.reference:
            p.error('use --generalization with optional --hermes')
        from generalization import measure
        return measure(args.hermes)
    if args.reasoning:
        if args.human or args.expanded or args.faculties or args.horizon or args.transfer or args.paired or args.rounds!=1 or args.quality or args.dense_only or args.reference:
            p.error('use --reasoning with optional --fetch and --hermes')
        from transfer_cpu import benchmark
        return benchmark(args.fetch,args.hermes)
    if args.fetch and not args.human:
        p.error('--fetch requires --human')
    if args.human:
        if args.expanded or args.faculties or args.horizon or args.transfer or args.paired or args.rounds!=1 or args.quality or args.dense_only or args.reference:
            p.error('use --human with optional --fetch and --hermes')
        from human import benchmark
        return benchmark(args.fetch, args.hermes)
    if args.expanded:
        if args.faculties or args.horizon or args.transfer or args.paired or args.rounds!=1 or args.quality or args.dense_only:
            p.error('use --expanded with optional --hermes')
        from expanded import main as expanded
        return expanded(['--live' if args.hermes else '--recorded'])
    if args.faculties:
        if args.horizon or args.transfer or args.paired or args.rounds != 1 or args.quality or args.reference:
            p.error('use --faculties with optional --hermes and --dense-only')
        from faculties import evaluate as record_faculties
        folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        folder.mkdir(parents=True)
        print(folder, flush=True)
        modes = ['general', 'horizon'] if args.dense_only else ['general-core', 'horizon-core']
        return record_faculties(folder, modes + (['hermes'] if args.hermes else []))
    if args.horizon:
        if args.transfer or args.paired or args.rounds!=1:
            p.error('use one horizon round and one scenario set')
        from horizon import benchmark
        return benchmark(args)
    if args.transfer and args.paired:
        p.error('select one scenario set')
    if args.transfer or args.paired:
        from transfer import transfer
        return transfer(args)
    modes=['original','raw','dense']
    bank_info=json.loads((ROOT/'artifacts/dialogue/core.json').read_text())
    bank=Path(os.environ.get('ARIAES_BANK',ROOT/'runs'/bank_info['build']/'core.bin'))
    if not args.dense_only:
        if bank.exists() or 'ARIAES_BANK' in os.environ:
            modes+=['raw-core','core']
        else:
            print('No local specialist bank. Measuring the compact engines only.',file=sys.stderr)
    if args.hermes:
        modes.append('hermes')
    cases=json.loads(CASES.read_text())
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    summary=dict(build=folder.name,scenarios=hashlib.sha256(CASES.read_bytes()).hexdigest(),engines={})
    summary.update(rounds=args.rounds,backbone=hashlib.sha256((ROOT/'artifacts/dialogue/ariaes.bin').read_bytes()).hexdigest(),
                   bank=os.environ.get('ARIAES_BANK_SHA256',bank_info['sha256']) if 'core' in modes else None)
    for i in range(args.rounds):
        for mode in modes[i%len(modes):]+modes[:i%len(modes)]:
            result=run(mode,cases)
            (folder/f'{mode}-{i}.json').write_text(json.dumps(result,indent=2)+'\n')
    for mode in modes:
        runs=[json.loads((folder/f'{mode}-{i}.json').read_text()) for i in range(args.rounds)]
        rows=[row for r in runs for row in r['rows']]
        times=sorted(row['ms'] for row in rows if row['reply'])
        neural=[row for row in rows if row['tokens'] and row['reply']]
        scores=dict(turns=len(rows),returned=len(times),completed=sum(r['complete'] for r in rows),
                    numeric_pass=sum(r.get('numeric_pass',False) for r in rows),
                    value_pass=sum(r.get('value_pass',False) for r in rows),
                    generated_turns=len(neural),expert_calls=sum(r.get('expert_calls',0) for r in rows),
                    generated_median_ms=statistics.median(r['ms'] for r in neural) if neural else None,
                    first_token_ms=statistics.median(r['first_ms'] for r in neural) if mode=='hermes' and neural else None,
                    numeric_total=sum('numeric_pass' in r for r in rows),
                    median_ms=statistics.median(times) if times else None,
                    p95_ms=times[(len(times)*95-1)//100] if times else None,
                    peak_mib=max(r['peak_bytes'] for r in runs)/1048576,
                    load_ms=statistics.median(r['load_ms'] for r in runs))
        summary['engines'][mode]=scores
        print(mode,scores)
    (folder/'metrics.json').write_text(json.dumps(summary,indent=2)+'\n')
    if args.quality:
        (folder/'quality.json').write_text(json.dumps(evaluate(run,modes),indent=2)+'\n')
    print('Reports:',folder)

if __name__=='__main__':
    main()
