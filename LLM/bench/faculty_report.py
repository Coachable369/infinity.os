"""Summarize matched assessments without blending dissimilar skills or double-counting repetitions."""
import json
from standard import ROOT, read, digest
from versions import validate

# ------------------------=
# FUNC: summarize
# DESC: Verify the entire promotion decision then pair only forms with recorded Hermes outcomes.
# ------------------=
def summarize():
    entries=read(ROOT/'artifacts/versions.json')['versions']
    version='0.11.0'
    entry=entries[version]
    path=ROOT/'bench/results/releases'/version/'assessment.json'
    if digest(path)!=entry['evidence_sha256']:
        raise ValueError('unverified assessment')
    evidence=read(path)
    validate(dict(promoted=entry['parent'],versions={entry['parent']:entries[entry['parent']]}),version,entry,evidence)
    arms=['before_unassisted','after_unassisted','after_assisted','after_augmented','Hermes']
    results={}
    for name,suite,groups in [
        ('fluid','fluid_transfer',['mapping']),
        ('abstract','induction',['abstract']),
        ('verbal','depth',['verbal']),
        ('quantitative','fluid_transfer',['extrapolation']),
        ('generalization','path_transfer',['bounded_walk','exact_walk'])]:
        records=[t['scores'] for t in evidence[suite]['forms']]
        row={arm:sum(t[arm][k]['correct'] for t in records for k in groups) for arm in arms}
        row['n']=sum(t['Hermes'][k]['n'] for t in records for k in groups)
        results[name]=row
    matched=[t for t in evidence['forms'] if t.get('hermes') is not None]
    memory={'n':sum(len(t['after']['unassisted']['raw']['memory']) for t in matched)}
    for arm in arms:
        if arm=='Hermes':
            memory[arm]=sum(t['hermes']['ordered'] for t in matched)
        else:
            stage,mode=arm.split('_')
            memory[arm]=sum(t[stage][mode]['domains']['ordered'] for t in matched)
    results['working_memory']=memory
    return dict(assessment=entry['evidence_sha256'],parent=entry['parent'],version=version,results=results)

if __name__=='__main__':
    print(json.dumps(summarize(),indent=2))
