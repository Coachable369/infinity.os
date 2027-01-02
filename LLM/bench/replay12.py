"""Replay historical protocols with an explicitly external, non-promotable experimental reader."""
from archive_paths import run_file
import json
import os
import numpy as np
from standard import ROOT,OUT,BIN,locked,assess,read,digest,seal,lexical
from reason_gate import challenge,generate,paired
from simverb import PARENT,paths
from versions import index_gain
from experimental12 import Research
from augmented import assist
import depth,induction,geometry_transfer,reason_transfer,concept_transfer,fluid_transfer,structure_transfer,path_transfer
from language12 import trials,protocol
from replicate12 import sample,lock
from activation12 import REPLICA,REFERENCE
from cross_domain import physical
from verbal_study import summarize
from human_hermes import fingerprint

# ------------------------=
# FUNC: transfer
# DESC: Pair every answer and reference before reporting results including the earlier physical sample.
# ------------------=
def transfer(engine):
    result = {}
    for ref,rows in [(REFERENCE,trials()),(REPLICA,sample()),('20261231T084747668686Z-13678',physical())]:
        src = ROOT/'runs'/ref
        h,p = read(src/'hermes.json'),read(run_file(src, 'json'))
        qs = [q for _,q,_ in rows]
        if (h['build']!=ref or h['sha256']!=p['sha256'] or h['sha256']!=fingerprint(qs)
                or (ref==REFERENCE and protocol(rows)!=read(src/'lock.json'))
                or (ref==REPLICA and lock(rows)!=read(src/'lock.json'))
                or (ref not in (REFERENCE,REPLICA) and seal(rows)!=read(src/'lock.json')['keys'])):
            raise ValueError('invalid reference')
        margins = engine.batch(qs)
        for name in sorted({g for g,_,_ in rows}):
            idx = [i for i,(g,_,_) in enumerate(rows) if g==name]
            arms = dict(parent=np.array(p['margins'])[idx],Hermes=np.array([a-b for a,b in h['logits']])[idx],
                        candidate=np.array(margins)[idx])
            stats = summarize(np.array([rows[i][2] for i in idx]),arms)
            print(name,stats['candidate'],flush=True)
            stats.update(reference=ref,keys=seal([rows[i] for i in idx]),margins=arms['candidate'].tolist())
            result[name] = stats
    return result

# ------------------------=
# FUNC: check_transfer
# DESC: Require complete new panels and retain accuracy and coverage against both prior references.
# ------------------=
def check_transfer(results):
    old = read(ROOT/'bench/results/candidate12/physical.json')
    expected = {'causal','physical','ecare-validation','snli-validation','rte','piqa','replication'}
    if set(results)!=expected:
        raise ValueError('missing transfer panel')
    for name,row in results.items():
        n = 100 if name=='causal' else 192
        if row['n']!=n or len(row['margins'])!=n or row['Hermes']['answered']!=n:
            raise ValueError('incomplete responses')
        controls = [row['parent']]
        if name in ('causal','physical'):
            if row['Hermes']!=old[name]['Hermes'] or row['parent']!=old[name]['parent']:
                raise ValueError('historical reference drift')
            controls.append(old[name]['candidate'])
        for metric in ('correct','answered'):
            if row['candidate'][metric]<max(control[metric] for control in controls):
                raise ValueError(f'{name} {metric} declined')

# ------------------------=
# FUNC: run
# DESC: Rescore eight extensions and four forms with original scoring and no registry access for writing.
# ------------------=
def run(engine=None,reader_path=None):
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir()
    print(folder,flush=True)
    if engine is None:
        engine = Research()
        reader_path = ROOT/'experimental12.py'
    path = ROOT/'bench/results/releases/0.11.0/assessment.json'
    if digest(path)!=PARENT['evidence_sha256']:
        raise ValueError('parent drift')
    old = read(path)
    bank,model = paths(PARENT)
    record = dict(build=folder.name,parent=digest(path),seed=old['seed'],forms=[],promoted=False,
                  human_iq=None,reader=digest(reader_path),binary=digest(BIN/'assess'))
    record['transfer'] = transfer(engine)
    (folder/'transfer.json').write_text(json.dumps(record,allow_nan=False)+'\n')
    check_transfer(record["transfer"])
    sheets = [locked(folder/'images'),generate(folder,read(OUT/'replication.json')['seed']),
              challenge(folder,15800028201764375040),challenge(folder,old['seed'])]
    suites = dict(depth=depth,induction=induction,geometry=geometry_transfer,composition=reason_transfer,
                  concepts=concept_transfer,fluid_transfer=fluid_transfer,structure_transfer=structure_transfer,
                  path_transfer=path_transfer)
    for key,suite in suites.items():
        forms = suite.locked_forms()
        prior = old[key]
        if ([s['form'] for s in prior['forms']]!=[seal(s) for s in forms] or
                suite.reference()!=[v for s in prior['forms'] for v in s['margins']['Hermes']]):
            raise ValueError('unmatched suite')
        qs = [q for form in forms for _,q,_,_ in form]
        raw = engine.batch(qs)
        supported = [s or v for s,v in zip(lexical(qs),raw,strict=True)]
        extra = assist(qs,supported,[])[0]
        trials_out = []
        start = 0
        for rows,p in zip(forms,prior['forms'],strict=True):
            m = {'Hermes':p['margins']['Hermes']}
            for mode,arm in zip(depth.MODES,[raw,supported,extra],strict=True):
                m['before_'+mode] = p['margins']['after_'+mode]
                m['after_'+mode] = arm[start:start+len(rows)]
            start += len(rows)
            trials_out.append(dict(form=seal(rows),margins=m,
                                   scores={k:depth.summarize(rows,v,suite.FORM) for k,v in m.items()}))
        record[key] = dict(protocol=suite.PROTOCOL_SHA,hermes=depth.MODEL_SHA,reference=suite.HERMES,forms=trials_out)
        print(key,len(qs),flush=True)
    for i,s in enumerate(sheets):
        before = old['forms'][i]['after']
        if before['form']!=seal(s):
            raise ValueError('form drift')
        after = assess(s,model,bank,True,experimental=engine)
        gate = paired(s,before,after)
        for key,suite in suites.items():
            gate = depth.combined(gate,record[key]['forms'][i],suite.FORM)
        record['forms'].append(dict(form=seal(s),before=before,after=after,gate=gate))
        print(i,gate['regressions'],gate['improved'],flush=True)
        (folder/'scores.json').write_text(json.dumps(record,allow_nan=False)+'\n')
    index_gain(PARENT,record,'0.11.0')
    depth.validate_depth(record)
    if not all(row['gate']['improved'] for row in record['forms']):
        raise SystemExit(1)

if __name__=='__main__':
    run()
