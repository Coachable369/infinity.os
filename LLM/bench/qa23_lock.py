"""Prospective prose controls. Never imported by the reader or training code."""
import random
from qa22_history import *
from qa17_ref import MODEL,forward,DEST

# ------------------------=
# FUNC: panel
# DESC: Reserve unseen constructions and names. Vary query direction and choice order independently.
# ------------------=
def panel():
    rng=random.Random(772319)
    forms=[
      ('{c} is positioned below {b}. {a} rests high above {b}.','{x} is higher than {y}'),
      ('{b} was preceded by {a}. {b} finished earlier than {c}.','{x} preceded {y}'),
      ('{c} contains {b}. {a} is nested within {b}.','{x} lies inside {y}'),
      ('{b} is to the east of {a}. {c} is right of {b}.','{x} is west of {y}'),
      ('{b} weighs less than {a}. {b} is more massive than {c}.','{x} outweighs {y}'),
      ('{b} runs faster than {c}. {a} is quicker than {b}.','{x} is faster than {y}'),
      ('{a} is a power source of {b}. {c} receives power from {b}.','{x} feeds {y}'),
      ('{a} started the reaction. {c} was triggered by {a}.','{x} caused {y}'),
      ('{c} was opened by {a}. {b} opened {d}.','{x} opened {y}'),
      ('{a} possesses {c}. {b} owns {d}.','{x} owns {y}'),
      ('{b}, which is above {c}, is beneath {a}.','{x} is above {y}'),
      ('{a} and {d} are both earlier than {b}. {c} came after {b}.','{x} came before {y}'),
      ('{a} is under {d}. {c} is beneath {b}. {b} lies below {a}.','{x} is above {y}'),
      ('{a} supplies electricity to {b}. {b} supplies energy to {c}.','{x} powers {y}'),
      ('{b} is slower than {a}. {b} outpaces {c}.','{x} is quicker than {y}'),
      ('{c} is enclosed by {b}. {a} is stored within {b}. {c} contains {a}.','{x} is inside {y}')]
    for i,(fact,ask) in enumerate(forms):
        for j in range(8):
            a,b,c,d=rng.sample('Evin Zarra Ovin Tano Brena Elsor Nimra Wera Ulzo Pael Virel Orsan'.split(),4)
            x,y=(a,c) if j%2 else (c,a)
            yes=j%2==1
            order=j%4<2
            stem=fact.format(a=a,b=b,c=c,d=d)+' Is there evidence that '+ask.format(x=x,y=y)+'?'
            opts=' A) Yes B) No' if order else ' A) No B) Yes'
            yield (i,stem+opts+' Answer A or B.',int(yes==order))

if __name__=='__main__':
    out=output()
    rows=list(panel())
    require(len(rows)==128 and len({q for i,q,y in rows})==128)
    lines=[q for _,q,_ in rows]+[flip(q) for _,q,_ in rows]
    pins=audit22()
    require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
    save(out,'rows',rows)
    save(out,'lock',dict(rows=seal(rows),inputs=seal(lines),pins=pins,
        source={p.name:digest(p) for p in ROOT.glob('amhr*.*')},seed=772319))
    print(digest(out/'lock.json'),flush=True)
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            parent=reader(db,base).parent
            for mode in ('adaptive','forced','rule','confidence','fixed'):
                r=Reflection(parent,models(),db,strategy=mode)
                save(out,mode,r.batch(lines))
        finally:
            base.close()
            db.close()
    start=metrics()
    raw=forward(lines)
    end=metrics()
    save(out,'Hermes',dict(values=[a-b for a,b,*_ in raw],cpu=end[1]-start[1],wall=end[0]-start[0]))
    print('sealed',len(lines),end[0]-start[0])
