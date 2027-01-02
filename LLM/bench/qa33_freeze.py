"""Lock new lexical transfer probes outside prior development and comparison sets."""
from qa14_base import output, save, digest, require
from simverb import pairs, trial, SOURCE_SHA
from matched import panel
from verbal import terms
import random


# ------------------------=
# FUNC: freeze
# DESC: Exclude prior operand pairs in either direction, then balance truth and choice order.
# ------------------=
def freeze(out):
    rng=random.Random(330013)
    old,_=trial()
    used={tuple(sorted((a,b))) for a,b,_ in pairs('500-dev')}
    for q in [q for q,_ in old]+[q for t in panel()[0] for q in t.prompts]:
        if parsed:=terms(q):
            used.add(tuple(sorted(parsed[:2])))
    pool=pairs('3000-test')
    rng.shuffle(pool)
    rows=[]
    counts=[0,0]
    for a,b,y in pool:
        k=tuple(sorted((a,b)))
        if k in used or counts[y]>=64 or not (a+b).isalpha():
            continue
        used.add(k)
        i=len(rows)//2
        counts[y]+=1
        stem=rng.choice([f'Is {a} close in meaning to {b}?',f'Does {b} mean roughly the same as {a}?'])
        for rev in (0,1):
            opts='A) No B) Yes' if rev else 'A) Yes B) No'
            rows.append(([f'{stem} {opts}. Answer A or B.',0],[i,rev,y^rev]))
    require(counts==[64,64])
    rng.shuffle(rows)
    save(out,'inputs',[q for q,_ in rows])
    save(out,'keys',[k for _,k in rows])
    save(out,'lock',dict(inputs=digest(out/'inputs.json'),keys=digest(out/'keys.json'),source=SOURCE_SHA))
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
