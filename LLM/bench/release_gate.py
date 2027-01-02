"""Offline promotion guard for the two frozen research forms, independent of CLI defaults."""
from archive_paths import run_file
import json
import os
from confirm import generate
from standard import ROOT, OUT, PARENT, gate, score, locked, read, digest, seal
from matched import panel, RESULTS
from human import score as rescore

# ------------------------=
# FUNC: verify
# DESC: Rebuild all scores possible from retained records and tie both passes to identical files.
# ------------------=
def verify(folder):
    primary = locked(folder/'primary')
    baseline = read(OUT/'before.json')
    candidate = read(OUT/'augmented.json')
    check = read(OUT/'replication.json')
    secondary = generate(folder,check['seed'])
    meta = read(OUT/'core.json')
    bank = ROOT/'runs'/meta['build']/'core.bin'
    paths = [bank,run_file(PARENT),ROOT/'artifacts/operators/operators.pt',
             ROOT/'structured.py',ROOT/'facility.py',ROOT/'bench/form.py',ROOT/'artifacts/relations/words.bin']
    if {p.name:digest(p) for p in paths}!=check['frozen']:
        raise ValueError('replication inputs changed')
    parent = read(PARENT/'core.json')
    if (meta['parent_sha256']!=parent['sha256'] or meta['sha256']!=digest(bank)
        or meta['device']!='cpu' or meta['updated']!=512 or meta['gain']<=0):
        raise ValueError('invalid continuation')
    tasks,norms = panel()
    retained = read(RESULTS/'after.json')
    for before,after,sheet,hermes,expected in [
            (baseline,candidate,primary,read(OUT/'hermes.json'),baseline['hermes']),
            (check['before'],check['after'],secondary,check['hermes'],check['domains'])]:
        if (before['bank']!=parent['sha256'] or after['bank']!=meta['sha256']
            or before['weights']!=after['weights'] or after['weights']!=meta['backbone_sha256']
            or after['operators']!=check['frozen']['operators.pt'] or after['audit']['overlap']
            or after['audit']['train_sha256']!=meta['train_sha256'] or score(sheet,hermes)!=expected):
            raise ValueError('unmatched assessment')
        for mode in ('unassisted','assisted','augmented'):
            prior = 'assisted' if mode=='augmented' else mode
            if before[prior]['human']!=retained[prior]:
                raise ValueError('prior panel drift')
            row = after[mode]['human']
            if rescore(tasks,norms,row['decisions'])!=row['scores']:
                raise ValueError('panel rescore disagreement')
        result = gate(before,after,sheet)
        if not result['passed']:
            raise ValueError(result['regressions'])
    return dict(forms=[seal(primary),seal(secondary)],passed=True,bank=meta['sha256'],
                operators=check['frozen']['operators.pt'],human_iq=None,
                changed_default=False,reference_target_met=False)

if __name__=='__main__':
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    record = verify(folder)
    print(record)
    (folder/'verified.json').write_text(json.dumps(record,indent=2)+'\n')
