"""Reconstruct the locked Ariaes vocabulary trial and a centralized exact-lexeme control."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import re
from bank import digest
from score import interval, contrast

# ------------------------=
# FUNC: seal
# DESC: Match Ariaes's canonical JSON protocol for teacher rows and queries.
# ------------------=
def seal(x):
    return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':')).encode()).hexdigest()

# ------------------------=
# FUNC: glossary
# DESC: Generate independent teaching examples and test relations without supplying solved chains.
# ------------------=
def glossary():
    rng=random.Random(311871)
    terms=['zu'+''.join(rng.choices('abcdefgjkmnpqruvwxyz',k=8)) for _ in range(128)]
    senses=['above','before','faster','heavier','inside','left']
    syntax=['is above','comes before','is faster than','is heavier than','is inside','is left of']
    ix=[rng.randrange(6) for _ in terms]
    pairs=[]
    for j,k in enumerate(ix):
        a,b,c=rng.sample(['Plen','Imri','Shin','Lenox','Vima','Sari','Kir','Ojo'],3)
        x,y=(c,a) if j%2 else (a,c)
        pairs.append(f'{a} {terms[j]} {b}. {b} {syntax[k]} {c}. Can we conclude that {x} {syntax[k]} {y}?')
    queries=[stem+f' A) {x} B) {y} Answer A or B.' for x,y in [('Yes','No'),('No','Yes')] for stem in pairs]
    return dict(zip(terms,[senses[i] for i in ix])),queries

# ------------------------=
# FUNC: prepare
# DESC: Require exact historical identity and retrieve a single definition using only the question.
# ------------------=
def prepare(trial,out):
    terms,queries=glossary()
    lock=json.loads((trial/'experiment.json').read_text())
    if seal(list(terms.items()))!=lock['words'] or seal(queries)!=lock['inputs']:
        raise ValueError('different language experiment')
    records=[]
    for assisted in (False,True):
        for q in queries:
            word,=[s for s in re.findall(r'\w+',q) if s in terms]
            prefix=f'Glossary: {word} means {terms[word]}. ' if assisted else ''
            records.append([prefix+q,0])
    out.mkdir(parents=True,exist_ok=False)
    (out/'inputs.json').write_text(json.dumps(records))
    print(digest(out/'inputs.json'))

# ------------------------=
# FUNC: evaluate
# DESC: Demand correctness under both answer orders and compare paired word-level changes.
# ------------------=
def evaluate(trial,out,files):
    arms={}
    for n in (0,10000):
        arms['Ariaes'+str(n)]=json.loads((trial/f'events{n}.json').read_text())['margins']
    for f in files:
        run=json.loads(f.read_text())
        if run['inputs']!=digest(out/'inputs.json') or len(run['predictions'])!=512:
            raise ValueError('mismatched predictions')
        arms[run['model']]=run['predictions'][:256]
        arms[run['model']+'+retrieval']=run['predictions'][256:]
    results={}
    for k,v in arms.items():
        hits=[int((1-2*(i%2))*x>0 and x*y<0) for i,(x,y) in enumerate(zip(v[:128],v[128:],strict=True))]
        results[k]=dict(n=sum(hits),terms=interval(hits),hits=hits)
    for k,z in results.items():
        if k.endswith('+retrieval'):
            z['paired']=contrast(z['hits'],results[k.split('+')[0]]['hits'])
    (out/'results.json').write_text(json.dumps(results,indent=2))
    print({k:v['n'] for k,v in results.items()})

if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('trial',type=Path)
    p.add_argument('out',type=Path)
    p.add_argument('files',nargs='*',type=Path)
    args=p.parse_args()
    if args.files:
        evaluate(args.trial,args.out,args.files)
    else:
        prepare(args.trial,args.out)
