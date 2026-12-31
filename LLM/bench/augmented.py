"""Additional assisted research arm. Never label structured operators as base model results."""
import torch
from facility import load,ROOT
from structured import binary,study,recall
from standard_hermes import pick

MODEL = ROOT/'artifacts/operators'

# ------------------------=
# FUNC: assist
# DESC: Dispatch unlabeled prompts only. Keep independent recall queries isolated from the study text.
# ------------------=
@torch.inference_mode()
def assist(prompts,baseline,trials):
    torch.set_num_threads(1)
    net,ids = load(MODEL)
    logits = [binary(net,ids,p) for p in prompts]
    result = [v if v is not None else b for v,b in zip(logits,baseline,strict=True)]
    memories = []
    for s,d,q in trials:
        state = study(net,s)
        del s
        memories.append([pick(row) for row in recall(net,state,d,q)])
    return result,memories,sum(v is not None for v in logits)
