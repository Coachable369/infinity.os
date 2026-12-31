"""Run independently of the optimizer and keep the final forms outside its inputs."""
from cognition import fingerprint
from corpus import words
from recall import continuation
from transfer_curriculum import expand

# ------------------------=
# FUNC: audit
# DESC: Replay and verify the actual tokenized training corpus, including calibration, before scoring.
# ------------------=
def audit(sheet,prompts,manifest):
    _,vocab,_,groups,_,cal = continuation()
    if 'extra' in manifest and expand(vocab,groups,cal)!=manifest['extra']:
        raise ValueError('curriculum drift')
    if fingerprint(groups)!=manifest['train_sha256']:
        raise ValueError('unknown training corpus')
    used = {tuple(words(q,True)) for rows in [*groups.values(),cal] for _,_,q in rows}
    if "continuation" in manifest:
        from reason_train import curriculum,signature
        rows = curriculum()
        if signature(rows)!=manifest["continuation"]:
            raise ValueError("continuation corpus drift")
        used.update(tuple(words(q,True)) for g in rows.values() for q,*_ in g)
        from reason_train import ROOT,digest
        import json,torch
        src = ROOT/"runs"/manifest["encoder"]
        metadata = json.loads((src/"training.json").read_bytes())
        if metadata["sha256"]!=manifest["encoder_sha256"]:
            raise ValueError("encoder mismatch")
        if "inputs_sha256" in metadata:
            if digest(src/"inputs.json")!=metadata["inputs_sha256"] or digest(src/"state.pt")!=metadata["optimizer_sha256"]:
                raise ValueError("changed augmented tokens")
            vocab = torch.load(src/"state.pt",map_location="cpu",weights_only=True)["vocab"]
            used.update(tuple(vocab[i] for i in row[1:-1]) for row in json.loads((src/"inputs.json").read_bytes()))
    unique = [*prompts,*[' '.join([study,delay,q]) for study,delay,qs,_ in sheet['memory'] for q in qs]]
    keys = [tuple(words(q,True)) for q in unique]
    if len(keys)!=len(set(keys)):
        raise ValueError('assessment duplicates')
    mapping = {tuple(words(q,True)) for q,_ in sheet['speed']}
    if len(mapping)!=9 or used.intersection(keys) or used.intersection(mapping):
        raise ValueError('contamination or incomplete speed key')
    return dict(train_sha256=manifest['train_sha256'],unique=len(keys),mapping=len(mapping),overlap=0)
