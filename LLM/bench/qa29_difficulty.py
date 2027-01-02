"""Secondary upper-tail resolution audit. Independent rank respondents, previously seen items."""
from collections import Counter
from statistics import NormalDist
import csv
import random
import re
from human_data import archive
from human import band, score
from matched import panel, ORIGINAL, RESULTS, evaluate, fingerprint
from qa14_base import require, read, save, output, digest
from qa29_score import empirical
from pathlib import Path
import sys


# ------------------------=
# FUNC: observations
# DESC: Recover the retained item credits in the exact order of the locked assessment.
# ------------------=
def observations():
    excluded=set(read(ORIGINAL)['excluded_indices'])
    with archive('FSIQ_0.1_data.zip',False) as z:
        fields=[f'{s}Q{i}s' for s,n in [('V',7),('R',6),('M',6)] for i in range(1,n+1)]
        rows=csv.DictReader(z.read('FSIQ_0.1_data/data.csv').decode().splitlines())
        study=[[int(r[f]) for i,f in enumerate(fields) if i not in excluded] for r in rows]
    with archive('VIQT_data.zip',False) as z:
        lines=z.read('VIQT_data/codebook.txt').decode().splitlines()
        keys=[s.split()[:2] for s in lines if re.match(r'^Q\d+\s',s)]
        require(len(keys)==45 and len(fields)==19)
        rows=csv.DictReader(z.read('VIQT_data/VIQT_data.csv').decode('latin1').splitlines(),delimiter='\t')
        words=[[100 if r[name]==key else 0 if r[name]=='-1' else -35
                for i,(name,key) in enumerate(keys,len(fields)) if i not in excluded] for r in rows]
    return study,words


# ------------------------=
# FUNC: split
# DESC: Select difficult items strictly within a separate human development partition.
# ------------------=
def split(tasks,rows,expected,counts,seed):
    require(Counter(map(sum,rows))==expected and all(len(r)==len(tasks) for r in rows))
    order=list(range(len(rows)))
    random.Random(seed).shuffle(order)
    cut=len(rows)//4
    dev,ref=order[:cut],order[cut:]
    require(cut>0 and not set(dev).intersection(ref))
    chosen=[]
    for name,n in counts.items():
        indices=[j for j,t in enumerate(tasks) if t.section==name]
        require(0<n<len(indices))
        chosen.extend(sorted(indices,key=lambda j:(sum(rows[i][j] for i in dev)/tasks[j].maximum,j))[:n])
    other=sorted(set(range(len(tasks)))-set(chosen))
    result={}
    for label,indices in [('hard',chosen),('remainder',other)]:
        maximum=sum(tasks[j].maximum for j in indices)
        hist=Counter(sum(rows[i][j] for j in indices) for i in ref)
        require(max(hist)<=maximum)
        result[label]=dict(indices=indices,maximum=maximum,hist=sorted(hist.items()),
                           fraction=sum(x*n for x,n in hist.items())/(len(ref)*maximum))
    result.update(n=len(ref),selection=cut,optimistic_lower_percentile=100*band(len(ref),len(ref),0)[0])
    return result


# ------------------------=
# FUNC: audit
# DESC: Compare independent human ranks without pooling cohorts or extrapolating to a new IQ.
# ------------------=
def audit(out,run):
    tasks,norms=panel()
    study,words=observations()
    cut=sum(t.section!='pairs' for t in tasks)
    require(cut==17 and len(tasks)==61)
    target=NormalDist(100,15).cdf(165)
    forms={'reasoning':split(tasks[:cut],study,norms['total'],dict(V=3,R=3,M=3),349730),
           'vocabulary':split(tasks[cut:],words,norms['pairs'],dict(pairs=22),349731)}
    save(out,'forms',forms)
    path=RESULTS/'hermes.json'
    require(digest(path)=='bbfd8f84ab493aa975032aaf460621da4bc1250e85cf8233e248d2ebbaa81751')
    ref=read(path)
    require(ref['sha256']==fingerprint([p for task in tasks for p in task.prompts]))
    ariaes=read(run/'CAG.json')['human']
    require(score(tasks,norms,ariaes['decisions'])==ariaes['scores'])
    hermes=evaluate(tasks,norms,[a-b for a,b in ref['logits']])
    report={}
    for name,form in forms.items():
        hard=form['hard']
        offset=cut if name=='vocabulary' else 0
        record=dict(selection=form['selection'],reference=form['n'],hard=hard['fraction'],
                    remainder=form['remainder']['fraction'],target_percentile=100*target,
                    best_lower=form['optimistic_lower_percentile'],
                    sufficient_resolution=form['optimistic_lower_percentile']>=100*target)
        for arm,data in [('Ariaes',ariaes),('Hermes_archive',hermes)]:
            v=0
            for j in hard['indices']:
                t=tasks[j+offset]
                choice=data['decisions'][j+offset]
                if offset:
                    v+=100 if choice==t.key else 0 if choice is None else -35
                else:
                    v+=2*(choice&t.key).bit_count()-choice.bit_count()
            record[arm]=empirical(hard['hist'],v,hard['maximum'])
        print(name,record)
        report[name]=record
    save(out,'difficulty',dict(scores=report,form=digest(out/'forms.json'),history=digest(run/'CAG.json')))


if __name__=='__main__':
    audit(output(),Path(sys.argv[1]))
