"""Compare native Hermes with the batched CPU implementation on fixed, label-blind probes."""
import json
import os
from human_data import ROOT, load_study, load_vocabulary
from human_hermes import fingerprint
from human import REFERENCE
from hermes_matrix import native


# ------------------------=
# FUNC: main
# DESC: Verify one probe per section, then repeat the initial probe to check session isolation.
# ------------------=
def main():
    tasks,_ = load_study()
    pairs,_ = load_vocabulary()
    items = tasks+pairs
    prompts = [p for t in items for p in t.prompts]
    reference = json.loads(REFERENCE.read_bytes())
    if fingerprint(prompts)!=reference['sha256']:
        raise ValueError('prompt mismatch')
    ids = [0,56,104,152,0]
    logits = native([prompts[i] for i in ids],'choices')
    if len(logits)!=len(ids) or logits[0]!=logits[-1]:
        raise ValueError('nonrepeatable native decisions')
    checks = []
    for i,row in zip(ids,logits,strict=True):
        a,b = reference['logits'][i]
        checks.append(dict(probe=i,native=row[:2],native_selected=row[0]>row[1],batched_selected=a>b))
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    (folder/'native.json').write_text(json.dumps(dict(build=folder.name,checks=checks),indent=2)+'\n')
    if any(item['native_selected']!=item['batched_selected'] for item in checks):
        raise ValueError('native and batched choices differ')


if __name__=='__main__':
    main()
