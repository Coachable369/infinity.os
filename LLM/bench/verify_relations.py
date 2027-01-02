"""Verify the recorded CPU comparison from typed trial decisions and content fingerprints."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys
from expanded import ROOT, OUT, generate, prompt, summarize, validate
from review import score


# ------------------------=
# FUNC: check
# DESC: Recompute all tallies, validate source identities and compare a fresh Ariaes replay by choice ID.
# ------------------=
def check(replay):
    assets = ROOT/'artifacts/relations'
    meta = json.loads((assets/'training.json').read_bytes())
    for folder,files in [(assets,meta['sha256']),(ROOT,meta['inputs'])]:
        for file,digest in files.items():
            assert hashlib.sha256((folder/file).read_bytes()).hexdigest()==digest
    recorded = json.loads((OUT/'trials.json').read_bytes())
    updated = OUT.parent/'tenfold'
    report = json.loads((updated/'metrics.json').read_bytes())
    choices = json.loads((updated/'decisions.json').read_bytes())
    stems = json.loads((updated/'horizon-stem.json').read_bytes())
    text = ''.join(prompt(row)+'\n' for row in recorded)
    assert hashlib.sha256(text.encode()).hexdigest()==report['questions_sha256']
    items = generate()
    validate(items,[r['hermes_logits'] for r in recorded],text)
    actual = json.loads((replay/'trials.json').read_bytes())
    for example,ref,new,value,stem in zip(items,recorded,actual,choices,stems,strict=True):
        assert all(ref[k]==v for k,v in example.items())
        assert new['relations-core']==value and value in (None,0,1,2,3)
        assert new['horizon-core-stem']==stem and stem in (None,0,1,2,3)
        for mode in ['horizon-core','hermes']:
            assert new[mode]==ref[mode] and ref[mode] in (None,0,1,2,3)
    assert summarize(actual)==report['scores']
    control = json.loads((OUT/'qualification.json').read_bytes())
    assert len({recorded[r['id']]['group'] for r in control})==8
    assert control[0]==control[-1]
    assert all(r['native']==r['batched']==recorded[r['id']]['hermes'] for r in control)
    transfer = json.loads((updated/'novel.json').read_bytes())
    assert len({prompt(r) for r in transfer['trials']})==120
    assert not {prompt(r) for r in recorded}.intersection(prompt(r) for r in transfer['trials'])
    for group,models in transfer['scores'].items():
        sample = [r for r in transfer['trials'] if r['group']==group]
        assert Counter(r['key'] for r in sample)==Counter({k:10 for k in range(4)})
        for mode,total in models.items():
            assert total==sum(r[mode]==r['key'] for r in sample)
    return score(updated)


if __name__=='__main__':
    print(json.dumps(check(Path(sys.argv[1])),indent=2))
