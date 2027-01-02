"""Post-fix replay. Bind the changed search implementation separately from the pre-fix research lock."""
import json
import os
import sys
from pathlib import Path
from acf_replica import ROOT,OUT,LOCK,identity,panel,read,digest,resolve
from acf_eval import run

RECHECK = OUT/'recheck.json'

from release_compat import current_panel

# ------------------------=
# FUNC: revised
# DESC: Preserve the prompt lock and ensure only specified implementation artifacts changed in the follow-up.
# ------------------=
def revised():
    first = read(LOCK)
    actual = identity(first['seed'],panel(first['seed']))
    expected = dict(first,files_sha=dict(first['files_sha']))
    for f in ('LLM/acf/search.py',):
        expected['files_sha'][f] = digest(ROOT.parent/f)
    if actual!=current_panel(expected):
        raise ValueError('unplanned protocol drift')
    return actual

if __name__=='__main__':
    frozen = revised()
    if sys.argv[1:]==['seal']:
        with RECHECK.open('x') as f:
            f.write(json.dumps(frozen,indent=2)+'\n')
    elif sys.argv[1:]==['verify']:
        prior = read(OUT/'replicated.json')
        run(ROOT/'runs'/prior['reference'],RECHECK,panel,identity,resolve)
        current = read(ROOT/'runs'/os.environ['INFINITY_BUILD_ID']/'evaluation.json')
        if set(current['arms'])!=set(prior['arms']):
            raise ValueError('missing control')
        for name,control in prior['arms'].items():
            if current['arms'][name]['margins']!=control['margins']:
                raise ValueError(('decision drift',name))
    else:
        raise ValueError('seal once, then verify')
