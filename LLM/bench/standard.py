"""Score blind trials and require both paths to preserve every locked domain before promotion."""
from archive_paths import run_file
import argparse
import json
import os
import struct
import subprocess
import sys
from collections import Counter
from cognitive import ROOT, BIN, SUFFIX, compare, fresh, digest
from recall_transfer import contrasts
from matched import panel, lexical, evaluate, RESULTS
from form import LOCK, locked, seal
from standard_hermes import timed,pick
from reference import reference
from exclusion import audit

OUT = ROOT/'bench/results/standard'
PARENT = ROOT/'artifacts/recall'

# ------------------------=
# FUNC: read
# DESC: Require a complete JSON artifact, never a partial stream.
# ------------------=
def read(p):
    return json.loads(p.read_bytes())

# ------------------------=
# FUNC: score
# DESC: Keep abstentions and timeouts in the denominator, and require ordered recall without omissions.
# ------------------=
def score(sheet,data):
    if data['form']!=seal(sheet):
        raise ValueError('changed form')
    counts = Counter()
    for (domain,_,key),v in zip(sheet['items'],data['items'],strict=True):
        if type(v)!=int or v not in (-1,0,1):
            raise ValueError('invalid choice')
        counts[domain] += v==1-key
        counts[domain+'_answered'] += v!=-1
    for (_,_,_,key),output in zip(sheet['memory'],data['memory'],strict=True):
        if any(type(i)!=int or not -1<=i<=9 for i in output):
            raise ValueError('invalid memory response')
        counts['ordered'] += output==key
        counts['digits'] += sum(x==y for x,y in zip(output,key,strict=True))
    speed = data['speed']
    values = speed['predictions']
    t = speed['elapsed_ns']
    policy = sheet['policy']
    if (len(t)!=len(values) or len(t)>policy['items'] or t!=sorted(t)
        or any(type(v)!=int or not -1<=v<=8 for v in values)
        or any(x>=y for x,y in zip(t,t[1:]))
        or any(type(k)!=int or k<=0 or k>policy['seconds']*10**9 for k in t)):
        raise ValueError('invalid clock')
    counts['coding'] = sum(v==key for v,(_,key) in zip(values,sheet['speed'][policy['warmup']:]))
    counts['attempted'] = len(values)
    return dict(counts)

# ------------------------=
# FUNC: probe
# DESC: Send only model inputs and require a finite binary record per query.
# ------------------=
def probe(command,mode,lines,width):
    if any('\n' in p for p in lines):
        raise ValueError('bad record')
    raw = subprocess.check_output(command+[mode],input=('\n'.join(lines)+'\n').encode())
    return list(struct.unpack(f'<{len(lines)*width}f',raw))

# ------------------------=
# FUNC: assess
# DESC: Score one checkpoint with and without Relations, preserving identical nonverbal evidence.
# ------------------=
def assess(sheet,model,bank,operators=False,*,experimental=None):
    bankmeta = read(bank/'core.json')
    if digest(run_file(model))!=bankmeta['backbone_sha256']:
        raise ValueError('unpaired model')
    command = [BIN/'assess',run_file(model),bank/'core.bin',bankmeta['sha256']]
    trial = [q for _,q,_ in sheet['items']]
    tasks,norms = panel()
    old = [p for task in tasks for p in task.prompts]
    transfer = [*contrasts(),*fresh()]
    prompts = trial+old+[q+SUFFIX for _,q,_ in transfer]
    manifest = bankmeta if 'extra' in bankmeta else read(model/'training.json')
    checked = audit(sheet,prompts,manifest)
    neural = probe(command,'binary',prompts,1) if experimental is None else experimental.batch(prompts)
    support = lexical(prompts)
    assisted = [s or v for s,v in zip(support,neural,strict=True)]
    lines = ['\t'.join((study,delay,q)) for study,delay,qs,_ in sheet['memory'] for q in qs]
    logits = probe(command,'memory',lines,10)
    positions = iter(pick(logits[i:i+10]) for i in range(0,len(logits),10))
    recall = [[next(positions) for q in qs] for _,_,qs,_ in sheet['memory']]
    result = dict(form=seal(sheet),audit=checked,weights=bankmeta['backbone_sha256'],bank=bankmeta['sha256'],
                  helpers=sum(s!=0 for s in support[:len(trial)]))
    if experimental is not None:
        result['experimental'] = True
    modes = [('unassisted',neural,recall,command+['coding']),('assisted',assisted,recall,command+['coding'])]
    if operators:
        from augmented import assist,MODEL
        values,memories,count = assist(prompts,assisted,[(s,d,q) for s,d,q,_ in sheet['memory']])
        result.update(operators=digest(MODEL/'operators.pt'),routed=count)
        modes.append(('augmented',values,memories,[sys.executable,ROOT/'facility.py',MODEL]))
    for mode,values,memories,worker in modes:
        data = dict(form=seal(sheet),items=[pick([v,0.]) for v in values[:len(trial)]],
                    memory=memories,speed=timed(worker,sheet))
        k = len(trial)+len(old)
        result[mode] = dict(raw=data,domains=score(sheet,data),
                            human=evaluate(tasks,norms,values[len(trial):k]),
                            transfer=compare(transfer,values[k:]))
    return result

# ------------------------=
# FUNC: gate
# DESC: Reject missing data and any decline in a required metric, even if another domain improved.
# ------------------=
def gate(before,after,sheet):
    failures = []
    if before['form']!=seal(sheet) or after['form']!=before['form']:
        raise ValueError('incomparable forms')
    for mode in ['unassisted','assisted']+(['augmented'] if 'operators' in after else []):
        a,b = before['assisted' if mode=='augmented' and mode not in before else mode],after[mode]
        for record in (a,b):
            if score(sheet,record['raw'])!=record['domains']:
                raise ValueError('raw results disagree')
        if set(a['transfer'])!=set(b['transfer']):
            raise ValueError('missing transfer data')
        fields = ['similarity','concept','fluid','rotation','digits','ordered','coding','attempted',
                  'similarity_answered','concept_answered','fluid_answered','rotation_answered']
        checks = [(k,a['domains'][k],b['domains'][k]) for k in fields]
        for section in ['V','R','M','total','without_memory','pairs']:
            checks.append((section,a['human']['scores'][section]['raw'],b['human']['scores'][section]['raw']))
        for k,x in a['transfer'].items():
            y = b['transfer'][k]
            if x['n']!=y['n']:
                raise ValueError('incomplete comparisons')
            for metric in ['correct','pairs_correct','answered']:
                checks.append((k+'_'+metric,x[metric],y[metric]))
        for k,x,y in checks:
            if not all(type(v) in (int,float) and abs(v)<1e6 for v in (x,y)):
                raise ValueError('invalid comparison')
            if y<x:
                failures.append([mode,k,x,y])
    return dict(passed=not failures,regressions=failures)

if __name__=='__main__':
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    print(folder,flush=True)
    sheet = locked(folder/'images')
    parser = argparse.ArgumentParser()
    parser.add_argument('--fetch',action='store_true')
    parser.add_argument('--operators',action='store_true')
    parser.add_argument('--bank',help='candidate run ID under LLM/runs')
    args = parser.parse_args()
    model = PARENT
    if args.fetch:
        from human_data import DIGESTS,archive
        for name in DIGESTS:
            archive(name,True).close()
    parent = read(model/'core.json')
    if args.bank:
        bank = (ROOT/'runs'/args.bank).resolve()
        if bank.parent!=ROOT/'runs':
            raise ValueError('expected a run ID')
        meta = read(bank/'core.json')
        if (meta['parent_sha256']!=parent['sha256'] or meta['updated']!=512
            or meta['device']!='cpu' or not meta.get('extra') or meta['gain']<=0):
            raise ValueError('invalid continuation')
    else:
        bank = ROOT/'runs'/parent['build']
    result = assess(sheet,model,bank,args.operators)
    ref = read(OUT/'hermes.json')
    result.update(build=folder.name,hermes=score(sheet,ref),hermes_build=ref['build'],human_iq=None)
    if not args.bank:
        (folder/'reference.json').write_text(json.dumps(reference(args.fetch),indent=2)+'\n')
        previous = read(RESULTS/'after.json')
        for mode in ['assisted','unassisted']:
            if result[mode]['human']!=previous[mode]:
                raise ValueError('prior results changed')
    else:
        before = read(OUT/'before.json')
        if before['bank']!=parent['sha256'] or before['weights']!=result['weights']:
            raise ValueError('incorrect anchor')
        result['gate'] = gate(before,result,sheet)
    for mode in ['assisted','unassisted','hermes']:
        print(mode,result[mode] if mode=='hermes' else result[mode]['domains'])
    if args.operators:
        print('augmented',result['augmented']['domains'])
    print(result.get('gate'))
    (folder/'scores.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')
    if 'gate' in result and not result['gate']['passed']:
        sys.exit(2)

    if args.bank:
        # Only passing trials receive an eligibility record. Never move the default model here.
        (folder/'primary-pass.json').write_text(json.dumps(dict(bank=result['bank'],form=LOCK,
            baseline=before['bank'],scores=digest(folder/'scores.json')),indent=2)+'\n')
