"""Run an isolated CPU binary decision for every candidate without passing reference labels."""
import hashlib
import json
import os
import time
from human_data import ROOT, load_study, load_vocabulary


# ------------------------=
# FUNC: fingerprint
# DESC: Bind every candidate and its position to the exact model input.
# ------------------=
def fingerprint(prompts):
    return hashlib.sha256(json.dumps(prompts,separators=(',',':')).encode()).hexdigest()


# ------------------------=
# FUNC: measure
# DESC: Score each prompt once and store only the anonymous logits and input fingerprint.
# ------------------=
def measure(prompts, folder):
    from hermes_matrix import forward
    start = time.monotonic()
    logits = forward(prompts)
    result = dict(build=folder.name,sha256=fingerprint(prompts),seconds=time.monotonic()-start,
                  logits=[row[:2] for row in logits])
    (folder/'hermes.json').write_text(json.dumps(result,indent=2)+'\n')
    return result


if __name__=='__main__':
    folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    folder.mkdir(parents=True)
    tasks,_ = load_study()
    pairs,_ = load_vocabulary()
    measure([p for t in tasks+pairs for p in t.prompts],folder)
