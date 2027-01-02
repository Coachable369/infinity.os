"""Compare actual CPU generations, optionally replaying completed external baselines."""
from archive_paths import run_file
from pathlib import Path
import hashlib
import json
import os
import statistics
from chat import ROOT, run
from quality import evaluate

CASES = Path(__file__).with_name('transfer.json')


# ------------------------=
# FUNC: summary
# DESC: Count complete outputs and strict numeric scores separately from throughput and abstentions.
# ------------------=
def summary(result):
    rows = result['rows']
    elapsed = sorted(r['ms'] for r in rows)
    replies = [r for r in rows if r['reply']]
    numeric = [r for r in rows if 'value_pass' in r]
    return dict(turns=len(rows), returned=len(replies), completed=sum(r['complete'] for r in rows),
                abstained=len(rows)-len(replies), truncated=sum(not r['complete'] for r in replies),
                numeric_complete_correct=sum(r['value_pass'] for r in numeric), numeric_total=len(numeric),
                median_returned_ms=statistics.median(r['ms'] for r in replies) if replies else None,
                p95_all_ms=elapsed[(len(elapsed)*95-1)//100],
                peak_mib=result['peak_bytes']/1048576,load_ms=result['load_ms'])


# ------------------------=
# FUNC: transfer
# DESC: Run context and single-turn neural controls against the same baseline prompts with no tools.
# ------------------=
def transfer(args):
    source_cases = CASES.with_name('paired.json') if args.paired else CASES
    cases=json.loads(source_cases.read_bytes())
    folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    previous=ROOT/'runs'/json.loads((ROOT/'artifacts/dialogue/core.json').read_text())['build']/'core.bin'
    current=ROOT/'artifacts/general'
    bank=Path(os.getenv('ARIAES_GENERAL_BANK',ROOT/'runs'/(current/'bank.id').read_text().strip()/'core.bin'))
    modes=['raw','single','general']
    if not args.dense_only:
        if previous.exists() or 'ARIAES_BANK' in os.environ:
            modes.append('raw-core')
        if bank.is_file() or 'ARIAES_GENERAL_BANK' in os.environ:
            modes.extend(['single-core','general-core'])
    if args.hermes or args.reference:
        modes.append('hermes')
    digest=hashlib.sha256(source_cases.read_bytes()).hexdigest()
    report=dict(build=folder.name,suite=source_cases.name,scenarios=digest,rounds=args.rounds,
                backbone=hashlib.sha256((run_file(current)).read_bytes()).hexdigest(),
                bank=os.getenv('ARIAES_GENERAL_SHA256',(current/'core.sha256').read_text().strip()) if 'single-core' in modes else None,
                engines={m:[] for m in modes})
    if 'hermes' in modes:
        report['hermes'] = dict(model='Hermes 3 Llama 3.2 3B Q4_K_M', max_new_tokens=40,
                                reference_replay=bool(args.reference))
    for i in range(args.rounds):
        for mode in modes[i%len(modes):]+modes[:i%len(modes)]:
            if mode=='hermes' and args.reference:
                source=Path(args.reference)
                result=json.loads(source.read_text())
                expected=[(j,k,p[0]) for j,case in enumerate(cases) for k,p in enumerate(case,1)]
                if [(r['case'],r['turn'],r['prompt']) for r in result['rows']]!=expected or any(
                        r['source']!='hermes' for r in result['rows']):
                    raise ValueError('incompatible Hermes reference')
                from chat import grade
                for r in result['rows']:
                    pair=cases[r['case']][r['turn']-1]
                    if len(pair)>1:
                        grade(r,pair[1])
                report['reference']=dict(run=source.parent.name,sha256=hashlib.sha256(source.read_bytes()).hexdigest())
            else:
                result=run(mode,cases,quiet=True)
            (folder/f'{mode}-{i}.json').write_text(json.dumps(result,indent=2)+'\n')
            scores=summary(result)
            report['engines'][mode].append(scores)
            print(mode,scores,flush=True)
    (folder/'metrics.json').write_text(json.dumps(report,indent=2)+'\n')
    if args.quality:
        scores=evaluate(run,[m for m in modes if m in ('raw','raw-core','single','single-core')],extra=True)
        (folder/'quality.json').write_text(json.dumps(scores,indent=2)+'\n')
    print('Reports:',folder)
