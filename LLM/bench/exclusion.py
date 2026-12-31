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
    unique = [*prompts,*[' '.join([study,delay,q]) for study,delay,qs,_ in sheet['memory'] for q in qs]]
    keys = [tuple(words(q,True)) for q in unique]
    if len(keys)!=len(set(keys)):
        raise ValueError('assessment duplicates')
    mapping = {tuple(words(q,True)) for q,_ in sheet['speed']}
    if len(mapping)!=9 or used.intersection(keys) or used.intersection(mapping):
        raise ValueError('contamination or incomplete speed key')
    return dict(train_sha256=manifest['train_sha256'],unique=len(keys),mapping=len(mapping),overlap=0)
