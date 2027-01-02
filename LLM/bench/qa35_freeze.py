"""Independent operator-composition probes. This generator imports no Ariaes inference code."""
import random
from qa14_base import output,save,digest,require


# ------------------------=
# FUNC: draw
# DESC: Use independent state simulation and varied wording, including inverse and underdetermined cases.
# ------------------=
def draw(rng,i):
    a,b,c,d=rng.sample(['Rowan','Vega','Juniper','Delta','Saffron','Indigo','Orion','Mars'],4)
    x,y,z=rng.sample(range(3,39),3)
    even=i%2==0
    names=[a,b,c,d]
    # Signed composition and order of operations.
    yield 'pipeline',f'Start with {x}. Subtract {y}, then double it. Finally add {z}. What value remains?',2*(x-y)+z,x-2*y+z
    yield 'reverse',f'A device multiplies its input by {z}, then subtracts {x}. Its output is {y*z-x}. What was the input?',y,y+1
    net=x*y+z
    yield 'packing',f'We have {net} stones. Each pouch holds {y} stones. How many stones are left over after filling as many pouches as possible?',net%y,(net+1)%y
    yield 'average',f'The average of {x} measurements is {y}. One measurement decreases by {2*x}. What is the new average?',y-2,y+2
    j=rng.randrange(4)
    vals=[x,y,z,2*x+y]
    yield 'state',f'The sequence is {", ".join(map(str,vals))}. Reverse it. Replace {vals[3-j]} with {x+y+z+40}. What is at position {j+1}?',x+y+z+40,vals[3-j]
    yield 'heading',f'{a} starts facing south. Turn left {x} quarter turns. Turn right {y} quarter turns. Which direction now?',('south','west','north','east')[(y-x)%4],('south','west','north','east')[(y-x+1)%4]
    yield 'displacement',f'{c} is {x} west of {a}. {d} is {y} east of {c}. {b} is {z} east of {d}. What is the signed displacement east of {b} from {a}?',y+z-x,x+y+z
    yield 'transfer',f'One {a} is worth {x} {b}. One {b} equals {y} {c}. One {c} buys {z} {d}. How many {d} are equivalent to 2 {a}?',2*x*y*z,x*y*z
    yield 'links',f'{c} points to {d}. {a} points to {c}. {b} points to {c}. Which destination do {a} and {b} share?',c,d
    yield 'role',f'{a} repairs {b}. {c} repairs {d}. Who plays the same role as {b}?',d,c
    yield 'order',f'{a} is faster than {b}. {c} is faster than {a if even else b}. Is there a unique fastest?',*(['yes','no'] if even else ['no','yes'])
    yield 'consistency',f'{a} happens before {b}. {b} happens before {c}. {c} happens before {d if even else a}. Are these statements consistent?',*(['yes','no'] if even else ['no','yes'])
    yield 'thermal',f'{b} at {x} degrees Celsius is in contact with {a} at {y} degrees Celsius. Which object will cool down?',*( [b,a] if x>y else [a,b])
    yield 'shadow',f'A {x} m tree has a shadow of {y} m. At the same sun angle on flat ground, how long is the shadow of a {x*z} m tree?',y*z,x*z
    yield 'override',f'{a} is off. {b} copies {a}. Set {b} to on. Is {b if even else a} on?',*(['yes','no'] if even else ['no','yes'])
    yield 'bounds',f'{a} weighs between {y} and {y+10} kg. {b} weighs {y-2 if even else y+3} kg. Is {a} necessarily heavier than {b}?',*(['yes','no'] if even else ['no','yes'])


# ------------------------=
# FUNC: freeze
# DESC: Record answer-free inputs separately and pair positions by the unrendered problem identity.
# ------------------=
def freeze(out):
    rng=random.Random(351729)
    rows=[]
    for i in range(10):
        for family,stem,v,w in draw(rng,i):
            assert str(v)!=str(w)
            for side,(a,b) in enumerate(((v,w),(w,v))):
                rows.append(([f'{stem} A) {a} B) {b} Answer A or B.',0],[family,i,side]))
    require(len(rows)==len({q for (q,_),k in rows})==320)
    rng.shuffle(rows)
    save(out,'inputs',[q for q,k in rows])
    save(out,'keys',[k for q,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ('inputs','keys')})
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
