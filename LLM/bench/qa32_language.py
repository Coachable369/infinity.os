"""Seal alternative formulations using disjoint human-annotated premises."""
import random
import re
from qa29_freeze import table,normalized,inference,DATA,SNLI,digest,require,save,output,pq


# ------------------------=
# FUNC: freeze
# DESC: Balance task polarity within each frame and exclude previous training and assessment premises.
# ------------------=
def freeze(out):
    require(digest(DATA/'snli-test.parquet')==SNLI)
    seen={normalized(p) for split in ['train','validation'] for p in table('snli-'+split)['premise'].to_pylist()}
    for _,s,_,_ in inference():
        seen.update(normalized(x) for x in re.findall(r'"([^"]+)"',s))
    rng=random.Random(320223)
    pool=pq.read_table(DATA/'snli-test.parquet').to_pylist()
    rng.shuffle(pool)
    counts=[0,0,0]
    rows=[]
    for row in pool:
        y=row['label']
        a,b=row['premise'],row['hypothesis']
        if y<0 or counts[y]>=(64,32,32)[y] or normalized(a) in seen:
            continue
        if max(len(a),len(b))>180 or not (a+b).isascii() or re.search(r'[\r\n?"]',a+b):
            continue
        seen.add(normalized(a))
        idx=counts[y]%4
        counts[y]+=1
        stem=(f'If "{a}", must "{b}" be true?',f'Does "{a}" guarantee that "{b}"?',
              f'Is "{b}" necessarily true given "{a}"?',f'From "{a}", can we infer that "{b}"?')[idx]
        i=len(rows)//2
        for side in [0,1]:
            yes=(side==0)==(y==0)
            options='A) Yes B) No' if yes else 'A) No B) Yes'
            rows.append(([f'{stem} {options} Answer A or B.',0],['speech',idx,i,side]))
        if sum(counts)==128:
            break
    require(counts==[64,32,32] and len({q for (q,_),k in rows})==256)
    rng.shuffle(rows)
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ['inputs','keys']})
    print(counts,digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
