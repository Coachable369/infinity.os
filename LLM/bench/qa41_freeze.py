"""Fresh disjoint draw from the same published sources and same paired scoring protocol."""
import random
import re
import sys
from qa37_freeze import FAMILIES, source, save, digest, read, folder, ROOT, output, require
from qa37_score import LOCK


# ------------------------=
# FUNC: freeze
# DESC: Exclude all earlier stems and unordered options before sampling new public questions.
# ------------------=
def freeze(out):
    parent=folder(97853)
    require(digest(parent/'lock.json')==LOCK)
    pins=read(parent/'lock.json')
    require(digest(parent/'inputs.json')==pins['inputs'])
    seen=set()
    for question,_ in read(parent/'inputs.json'):
        stem,a,b=re.split(r' [AB]\) ',question.removesuffix(' Answer A or B.'))
        seen.add((stem,*sorted((a,b))))
        seen.add(stem)
    rng=random.Random(410173)
    rows=[]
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
            seen.add(identity)
            i+=1
            if i==20:
                break
        require(i==20)
    rng.shuffle(rows)
    require(len(rows)==len({q for (q,_),_ in rows})==480)
    save(out,'inputs',[x for x,y in rows])
    save(out,'keys',[y for x,y in rows])
    save(out,'lock',dict(parent=LOCK,seed=410173,inputs=digest(out/'inputs.json'),keys=digest(out/'keys.json')))
    print(digest(out/'lock.json'))


# ------------------------=
# FUNC: story_form
# DESC: Reuse the archived story generator while withholding all earlier story draws.
# ------------------=
def story_form(out):
    from qa34_freeze import stories
    rng=random.Random(410175)
    rows=[]
    for i,(_,family,q,y,n) in enumerate(stories(rng,(folder(92274),folder(92967)))):
        for j,(a,b) in enumerate(((y,n),(n,y))):
            rows.append(([f'{q} A) {a} B) {b} Answer A or B.',0],['new',family,i,j]))
    rng.shuffle(rows)
    require(len(rows)==len({x[0] for x,k in rows})==240)
    save(out,'inputs',[x for x,k in rows])
    save(out,'keys',[k for x,k in rows])
    save(out,'lock',dict(seed=410175,inputs=digest(out/'inputs.json'),keys=digest(out/'keys.json')))
    print(digest(out/'lock.json'))


if __name__=='__main__':
    if sys.argv[1:]==['--stories']:
        story_form(output())
    elif not sys.argv[1:]:
        freeze(output())
    else:
        raise ValueError('unsupported form')
