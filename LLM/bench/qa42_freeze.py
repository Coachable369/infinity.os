"""Reserve a third disjoint public draw and separate unlabeled examples for diagnostics."""
import random
import re

from qa37_freeze import FAMILIES, source, save, digest, read, folder, ROOT, output, require
from qa37_score import LOCK
from qa41_events import FRESH


# ------------------------=
# FUNC: freeze
# DESC: Keep original rendering, sampling and grading conventions while excluding both prior panels.
# ------------------=
def freeze(out):
    seen=set()
    for number,pin in [(10419,FRESH),(97853,LOCK)]:
        src=folder(number)
        require(digest(src/'lock.json')==pin)
        pins=read(src/'lock.json')
        require(digest(src/'inputs.json')==pins['inputs'])
        for question,_ in read(src/'inputs.json'):
            stem,a,b=re.split(r' [AB]\) ',question.removesuffix(' Answer A or B.'))
            seen.add((stem,*sorted((a,b))))
            seen.add(stem)
    rng=random.Random(420171)
    rows=[]
    dev={}
    for name in FAMILIES:
        path=ROOT.parent/'build/ariaes/r37'/(name+'.json')
        require(digest(path)==pins['sources'][name])
        pool=list(source(path))
        rng.shuffle(pool)
        i=0
        for q,y,others in pool:
            if not q or not y or not others:
                continue
            foil=rng.choice(others)
            identity=(q,*sorted((y,foil))) if name=='snarks' else q
            if identity in seen or not foil or foil.lower()==y.lower():
                continue
            if any(re.search(r'\s[AB]\)\s',s) or not s.isascii() or not s.isprintable() for s in (q,y,foil)):
                continue
            if len(q)+len(y)+len(foil)+25>1500:
                continue
            for side,(a,b) in enumerate(((y,foil),(foil,y))):
                rows.append(([f'{q} A) {a} B) {b} Answer A or B.',0],['new',name,i,side]))
            seen.update((identity,q))
            i+=1
            if i==20:
                break
        require(i==20)
        dev[name]=[q for q,_,_ in pool if q and q not in seen][:5]
    rng.shuffle(rows)
    require(len(rows)==len({q for (q,_),_ in rows})==480)
    save(out,'inputs',[x for x,y in rows])
    save(out,'keys',[y for x,y in rows])
    save(out,'development',dev)
    save(out,'lock',dict(parents=[LOCK,FRESH],seed=420171,inputs=digest(out/'inputs.json'),
                         keys=digest(out/'keys.json'),development=digest(out/'development.json')))
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
