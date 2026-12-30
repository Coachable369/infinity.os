"""Behavioral checks for isolation, scoring and independent reference choices."""
import json
from battery import generate, prompt, FACULTIES
from expanded import CACHE, validate, summarize
from hermes_matrix import native


# ------------------------=
# FUNC: main
# DESC: Verify scoring with known outcomes and qualify one pre-selected native example per faculty.
# ------------------=
def main():
    rows = generate()
    scores = json.loads((CACHE/'hermes.json').read_bytes())
    validate(rows,scores,(CACHE/'questions.txt').read_text())
    for r in rows:
        r['horizon-core']=None
        r['relations-core']=r['key']
    for s in summarize(rows).values():
        assert s['horizon-core']['abstained']==s['horizon-core']['total']
        assert s['relations-core']['accuracy']==100
    assert len({prompt(r) for r in generate(81243)})==1600
    ids = [next(i for i,r in enumerate(rows) if r['group']==group) for group in FACULTIES]
    ids.append(ids[0])
    isolated=native([prompt(rows[i]) for i in ids],'choices')
    assert len(isolated)==len(ids) and isolated[0]==isolated[-1]
    decisions = []
    for i,logits in zip(ids,isolated,strict=True):
        choices = max(range(4),key=logits.__getitem__)
        decisions.append(dict(id=i,native=choices,batched=rows[i]['hermes'],native_logits=logits))
    (CACHE/'qualification.json').write_text(json.dumps(decisions,indent=2)+'\n')
    assert all(row['native']==row['batched'] for row in decisions)
    print([(r['id'],r['native'],r['batched']) for r in decisions])


if __name__=='__main__':
    main()
