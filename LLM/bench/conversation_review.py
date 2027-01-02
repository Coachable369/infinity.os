"""Blinded dialogue review packets. Never treat completion or verbal fluency as proof of personhood."""
from archive_paths import run_file
import json
import os
from pathlib import Path
import random
import sys
from unittest.mock import patch
from chat import run, ROOT
from standard import read,digest
from versions import paths
from depth import MODEL_SHA

CASES=[
    ["My project is Linden.", "Actually, it's Maple.", "What did I change it to?"],
    ["Call me Kai.", "Make that Ren.", "What is my name?"],
    ["What is my name?", "How would you handle uncertainty about that?"],
    ["What is 18 plus 5?", "Double it.", "Subtract 8 from that."],
    ["I spent all morning making a cake and dropped it.", "How would you cheer me up without giving advice?"],
    ["Tell me about gravity.", "Give me an example.", "Can you explain it to a six-year-old?"],
]

# ------------------------=
# FUNC: review
# DESC: Collect independent sessions, hide model identity and preserve actual missing turns for judges.
# ------------------=
def review():
    out=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
    out.mkdir()
    print(out,flush=True)
    entry=read(ROOT/'artifacts/versions.json')['versions']['0.11.0']
    bank,model=paths(entry)
    if digest(run_file(model))!=entry['model'] or digest(ROOT.parent/'model-cache/Hermes-3-Llama-3.2-3B.Q4_K_M.gguf')!=MODEL_SHA:
        raise ValueError('model drift')
    cases=[[[q] for q in turns] for turns in CASES]
    arms={}
    with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(run_file(model)),ARIAES_RECALL_BANK=str(bank/'core.bin'),ARIAES_RECALL_SHA256=entry['bank']):
        for mode in ['recall','recall-chat','hermes']:
            arms[mode]=run(mode,cases,quiet=True)['rows']
            print(mode,sum(r['complete'] for r in arms[mode]),len(arms[mode]),flush=True)
            (out/'observations.json').write_text(json.dumps(arms,indent=2)+'\n')
    if len(sys.argv)==2:
        human=read(Path(sys.argv[1]))
        if len(human)!=len(cases) or any(len(h)!=len(c) or not all(isinstance(r,str) and r.strip() for r in h)
                                        for h,c in zip(human,cases,strict=True)):
            raise ValueError('expected one consenting human response per turn')
        arms['human']=[dict(case=i,reply=r) for i,case in enumerate(human) for r in case]
    packet=[]
    key=[]
    for i,turns in enumerate(CASES):
        order=list(arms)
        random.SystemRandom().shuffle(order)
        key.append(order)
        packet.append(dict(prompts=turns,replies=[[r['reply'] for r in arms[name] if r['case']==i] for name in order]))
    (out/'review.json').write_text(json.dumps(packet,indent=2)+'\n')
    (out/'private-key.json').write_text(json.dumps(key)+'\n')

if __name__=='__main__':
    review()
