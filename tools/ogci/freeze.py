"""Build keyless inputs, a separate answer book and a SHA-256 manifest."""
import json
import random
import re
from collections import Counter
from pathlib import Path
import argparse
from bank import SEEDS, rows, digest, render

# ------------------------=
# FUNC: clean
# DESC: Normalize line boundaries for the native readers without deleting content.
# ------------------=
def clean(s):
    return ' '.join(str(s).split())

# ------------------------=
# FUNC: public
# DESC: Adapt public tasks to balanced two-choice probes, except exact open arithmetic and grids.
# ------------------=
def public(folder):
    import pyarrow.parquet as pq
    rng=random.Random(158206)
    for name in ('wino','arc','hella','mmlu'):
        table=pq.read_table(folder/(name+'.parquet')).to_pylist()
        sides=[0,1]*12
        rng.shuffle(sides)
        rng.shuffle(table)
        for t in table:
            if name=='wino':
                q=t['sentence']+' Fill the blank.'
                options=[t['option1'],t['option2']]
                k=int(t['answer'])-1
            if name=='arc':
                q=t['question']
                options=t['choices']['text']
                k=t['choices']['label'].index(t['answerKey'])
            if name=='hella':
                q=t['ctx']+' What happens next?'
                options=t['endings']
                k=int(t['label'])
            if name=='mmlu':
                q=t['question']
                options=t['options']
                k=int(t['answer_index'])
            a=clean(options[k])
            wrong=[clean(s) for s in options if clean(s)!=a]
            if not a or not wrong:
                continue
            b=rng.choice(wrong)
            q=clean(q)
            if max(len(render(q,a,b).encode()),len(render(q,b,a).encode()))>480 or ' A) ' in q or ' B) ' in q:
                continue
            side=sides.pop()
            yield name,render(q,b,a) if side else render(q,a,b),side,0
            if not sides:
                break
        if sides:
            raise ValueError('not enough rows '+name)
    gsm=[json.loads(s) for s in (folder/'gsm.jsonl').read_text().splitlines()]
    rng.shuffle(gsm)
    chosen=0
    for t in gsm:
        q=clean(t['question'])+' Return just the number.'
        if len(q.encode())<=480:
            yield 'gsm',q,t['answer'].split('#### ')[-1].strip().replace(',',''),12
            chosen+=1
            if chosen==12:
                break
    for path in sorted(folder.glob('*.grid')):
        task=json.loads(path.read_text())
        cases=task['train']
        prompt='Infer rule. Rows separated by /. Return grid only. '
        prompt+=' '.join(grid(t['input'])+' -> '+grid(t['output'])+'.' for t in cases)
        prompt+=' '+grid(task['test'][0]['input'])+' ->'
        if len(prompt.encode())<=480 and len(grid(task['test'][0]['output']))<=100:
            yield 'arc_grid',prompt,grid(task['test'][0]['output']),110

# ------------------------=
# FUNC: grid
# DESC: Encode each cell and all row boundaries losslessly.
# ------------------=
def grid(matrix):
    return '/'.join(''.join(map(str,row)) for row in matrix)

# ------------------------=
# FUNC: lock
# DESC: Commit to all items, keys, strata and the scoring protocol before evaluation.
# ------------------=
def lock(folder,source=None):
    folder.mkdir(mode=0o700,parents=True,exist_ok=False)
    requests=[]
    truth=[]
    for row in rows():
        key=row.pop('key')
        stem,a,b=[row.pop(k) for k in ('stem','left','right')]
        rev=row.pop('reverse')
        i=len(requests)
        requests.append([render(stem,a,b),0])
        truth.append(dict(row,key=key))
        if rev and row['split']=='final':
            requests.append([render(stem,b,a),0])
            truth.append(dict(row,split='reverse',key=1-key,parent=i))
    for part,q,k,n in (public(source) if source else []):
        requests.append([q,n])
        truth.append(dict(split='public',family=part,key=k))
    counts=Counter(t['split'] for t in truth)
    if counts['final']!=2400 or counts['reverse']!=240 or len(set(q for q,n in requests))!=len(requests):
        raise ValueError('invalid size or duplicate')
    for name,x in [('inputs',requests),('keys',truth)]:
        (folder/(name+'.json')).write_text(json.dumps(x,ensure_ascii=False,separators=(',',':'))+'\n')
    info=dict(version='OGCI-1',seeds=SEEDS,counts=dict(counts),
              files={p.name:digest(p) for p in folder.glob('*.json')},
              code={name:digest(Path(__file__).with_name(name)) for name in ('bank.py','freeze.py','score.py')},
              sources={p.name:digest(p) for p in source.iterdir() if p.suffix in ('.parquet','.grid','.jsonl')} if source else {})
    target=folder/'lock.json'
    target.write_text(json.dumps(info,indent=2,sort_keys=True)+'\n')
    print(digest(target),counts,Counter(t['family'] for t in truth if t['split']=='public'))

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('directory',type=Path)
    parser.add_argument('--public',type=Path)
    args=parser.parse_args()
    lock(args.directory,args.public)
