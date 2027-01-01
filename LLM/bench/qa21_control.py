"""Post hoc matched control for vocabulary contamination. No answer feedback or tuning."""
from qa21_text import frozen_rows
from qa21_freeze import *
from qa21_tasks import recode,parse,LEVELS

# ------------------------=
# FUNC: hints
# DESC: Restate the same annotations in the native lexicon with no answer-key access.
# ------------------=
def hints(q):
    g,v=parse(q)
    if g=='conditional':
        a,b,c,n=v
        return ('Only means need.',f'Item {n}. Set {a}. Set {b}. Set {c}.',
            f'If {a} then {b}. If {b} then {c}. Not {c}.',
            'If the second is false the first cannot be true.',
            'Take the first as true and check each rule.')
    if g=='schedule':
        a,b,c,d=v
        return ('Sequence means steps in time.',f'Four tasks {a} {b} {c} {d}. Last {b}.',
             f'{a} before {b}. {d} before {c}. {a} before {d}.',
             'Before means earlier in the list.','Check each rule for each choice.')
    if g=='analogy':
        a,b,c,d,n,h,m,k=v
        return ('Matches means same pattern.',f'First network {a} {b} {c} {d}. Next {n} {h} {m} {k}.',
            f'{a} to {b}. {a} to {c}. {c} to {d}. {n} to {h}. {n} to {m}. {m} to {k}.',
            'Each link keeps direction.','Compare input count and output count.')
    if g=='spatial':
        x,y=v
        return ('Mirror means reflection.',f'Point x {x} y {y}. Center zero.',
            'Mirror first then turn left.','Mirror changes y to negative y. Left turns east to north and north to west.',
            'Find the point after each step.')
    if g=='algebra':
        n,m=v
        return ('Two times means double.',f'Start {m}. Number {n}. Two steps.',
            f'Each output is {n} minus two times input.',
            'The first output is the second input.', 'Find each output in sequence.')
    return ('Switch means change state.',f'Lamp {v[0]}. Bits {v[1]}. Start off.',
         'Switch if next bit is different.', 'Two changes cancel.', 'Check each pair then count changes.')

# ------------------------=
# FUNC: panel
# DESC: Hold the original choice meanings and their order fixed across all cumulative additions.
# ------------------=
def panel(q,j):
    stem,opts=recode(q).split(' A) ')
    if not j:
        return recode(q)
    facts,last=stem.rsplit('. ',1)
    return facts+'. '+' '.join(hints(q)[:j])+' '+last+' A) '+opts

# ------------------------=
# FUNC: audit
# DESC: Refuse to score when a new token or context overflow would confound this control.
# ------------------=
def audit(out,r,base,rows):
    panels=[[panel(q,j) for g,q,y in rows] for j in range(6)]
    lines=[q for group in panels for q in group+list(map(flip,group))]
    unknown=Counter(w for q in lines for w in re.findall(r'[a-z]+|[^a-z?!.,\s]',q.lower()) if w not in r.words)
    print('unknown',unknown,'max bytes',max(map(len,lines)),flush=True)
    require(not unknown and all(panel(flip(q),j)==flip(panel(q,j)) for _,q,_ in rows for j in range(6)))
    ns=native(base,lines)
    require(all(status==0 for status,val in ns))
    save(out,'design',dict(hash=seal(lines),lexicon=seal(sorted(r.words)),source=digest(ROOT/'bench/qa21_control.py')))
    s=metrics()
    results=r.batch(lines)
    e=metrics()
    for j,key in enumerate(LEVELS):
        records=[]
        for i,(g,q,y) in enumerate(rows):
            a=288*j+i
            b=a+144
            m,f=results[a],results[b]
            records.append(dict(id=i,margin=m,reverse=f,correct=m*(2*y-1)>0,reversed_correct=f*(2*y-1)<0,
                                stable=m*(2*y-1)>0 and f*(2*y-1)<0,route=r.traces[a]['reason']))
        save(out,key,records)
        print(key,'correct,robust,sticky',sum(x['correct'] for x in records),sum(x['stable'] for x in records),
              sum(x['margin']*x['reverse']>0 for x in records),flush=True)
    save(out,'cost',dict(cpu=e[1]-s[1],elapsed=e[0]-s[0],rss=e[2:]))
    require(frozen_rows()==rows)

if __name__=='__main__':
    out=output()
    rows=frozen_rows()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            audit(out,reader(db,base),base,rows)
        finally:
            db.close()
            base.close()
