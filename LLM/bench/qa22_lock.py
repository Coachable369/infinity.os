"""Prospective evaluation generation only. No runtime or fitting imports this module."""
import random
from qa21_text import frozen_rows,LOCK
from qa21_freeze import output,seal,save,require,metrics,flip,identities,digest,ROOT,read,folder
from qa17_ref import MODEL,forward,DEST

# ------------------------=
# FUNC: prospective
# DESC: Withhold compositions, names, operation counts and roles from calibration.
# ------------------=
def prospective():
    rng=random.Random(228341)
    names='yarrow vaska novek zelto rivan perla thalen qori ulmo arken bemis cilva'.split()
    for family in range(12):
        keys=[0,1]*5
        rng.shuffle(keys)
        for i,y in enumerate(keys):
            a,b,c,d,e,f,g,h=rng.sample(names,8)
            u,v=rng.sample(range(3,19),2)
            p,q=rng.sample(range(2,10),2)
            z=''.join(rng.choices('01',k=9))
            n=sum(x!=y for x,y in zip(z,z[1:]))
            forms=[
              (f'{c} follows {b}. {a} precedes {b}. {d} follows {c}. Which comes first?',a,b),
              (f'{d} occurs after {b}. {c} occurs before {a}. {b} occurs after {a}. What is the order?',f'{c} {a} {b} {d}',f'{c} {b} {a} {d}'),
              (f'All {a} are {b}. All {b} are {c}. All {c} are {d}. {e} is not a {d}. Is {e} a {a}?','No','Yes'),
              (f'Every {a} is a {b}. Every {b} is a {c}. {e} is a {a}. Is {e} a {c}?','Yes','No'),
              (f'Point {a} begins at ({u}, -{v}). Rotate clockwise by 90 degrees then reflect across the vertical axis. Where does it end?',(v,-u),(-v,u)),
              (f'Start at ({u}, {v}). Reflect over the y axis then rotate 180 degrees about the origin. What is the final position?',(u,-v),(-u,-v)),
              (f'The function maps t to {p} plus {q} times t. Apply it three times to {u}. What is the output?',p*(1+q+q*q)+u*q**3,p*(1+q)+u*q**2),
              (f'A converter maps x to {p} times x minus {q}. Apply it twice to {u}. What is the result?',p*(p*u-q)-q,p*p*u-q),
              (f'Relay {a} begins on. Flip for every transition in {z}. What is the final state?',('on','off')[n%2],('off','on')[n%2]),
              (f'Signal {a} starts off. Toggle for every adjacent equal pair in {z}0. Is it on?',('No','Yes')[(9-n-int(z[-1]))%2],('Yes','No')[(9-n-int(z[-1]))%2]),
              (f'{a} connects to {b}. {b} connects to {c}. In another network {f} connects to {g}. {e} connects to {f}. Which node matches {b}?',f,e),
              (f'{b} must precede {d}. {a} must follow {d}. {c} must precede {b}. Which comes last?',a,d)]
            stem,right,wrong=forms[family]
            require(right!=wrong)
            l,r=(right,wrong) if y else (wrong,right)
            yield f'transfer/{family}',f'{stem} A) {l} B) {r} Answer A or B.',y

if __name__=='__main__':
    out=output()
    rows=frozen_rows()+list(prospective())
    require(len(rows)==len(set(q for _,q,_ in rows))==264)
    tests=[q for _,q,_ in rows]+[flip(q) for _,q,_ in rows]
    require(digest(ROOT.parent/MODEL)==read(DEST/'panel.json')['hermes'])
    save(out,'rows',rows)
    save(out,'lock',dict(rows=seal(rows),baseline=LOCK,pins=identities(),tests=seal(tests)))
    print(digest(out/'lock.json'),flush=True)
    s=metrics()
    raw=forward(tests)
    end=metrics()
    margins=[a-b for a,b,*_ in raw]
    save(out,'Hermes',dict(margins=margins,cpu=end[1]-s[1],elapsed=end[0]-s[0],rss=end[2:]))
    print('Hermes',len(margins),end[0]-s[0])
