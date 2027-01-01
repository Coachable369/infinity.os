"""OGCI 1.0. Generate the assessment and key outside of any inference process."""
import hashlib
import json
import random
from pathlib import Path

SEEDS = (912867, 733133)
FAMILIES = {
    'fluid': 'machine parity token_exchange inverse',
    'verbal': 'negation quantifier correction entailment',
    'abstract': 'alternation symmetry mapping odd_pair',
    'quantitative': 'remainder discount rate mean',
    'spatial': 'turn offset reflection cube',
    'memory': 'position update reversal interleave',
    'causal': 'intervention confound chain blocker',
    'physical': 'balance floating heat shadow',
    'associative': 'role join shared_neighbor link',
    'generalization': 'cipher transfer recurrence convention',
    'experience': 'definition mistake exception extension',
    'metacognition': 'missing inconsistent critique uncertainty',
}

# ------------------------=
# FUNC: digest
# DESC: Compute a streaming file commitment, including large local models.
# ------------------=
def digest(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream,'sha256').hexdigest()

# ------------------------=
# FUNC: nonce
# DESC: Draw a pronounceable nonce independently of truth labels.
# ------------------=
def nonce(r):
    return ''.join(r.choice('bdfghjklmnprstvwz')+r.choice('aeiou') for _ in range(3)).capitalize()

# ------------------------=
# FUNC: render
# DESC: Give every binary reader exactly the same user message.
# ------------------=
def render(stem, first, second):
    return f'{stem} A) {first} B) {second} Answer A or B.'

# ------------------------=
# FUNC: task
# DESC: Return a stem, verified answer and distinct distractor for one generated instance.
# ------------------=
def task(f,r,d):
    a,b,c,e = list(dict.fromkeys(nonce(r) for _ in range(10)))[:4]
    x,y,z = r.sample(range(2,10+d*4),3)
    xs = r.sample(range(10,99),d+3)
    s = ' '.join(map(str,xs))
    i = r.randrange(len(xs))
    bit = r.randrange(2)
    yes,no = ('Yes','No') if bit else ('No','Yes')
    if f=='machine':
        return f'Rule: multiply by {x}, then add {y}. Input {z}. Output?',x*z+y,x*(z+y)
    if f=='parity':
        return f'{a} toggles on each odd signal. Initially off. Signals {s}. Final state?',*(['on','off'] if sum(xs)%2 else ['off','on'])
    if f=='token_exchange':
        return f'One {a} buys {x} {b}. Each {b} buys {y} {c}. How many {c} for {z} {a}?',x*y*z,x*y*z+x
    if f=='inverse':
        return f'{a} adds {x} to its input then triples the sum. Output {3*(y+x)}. Input?',y,y+x
    if f=='negation':
        return f'{a} denied that {b} had left. Which claim did {a} reject?',f'{b} left',f'{b} stayed'
    if f=='quantifier':
        return f'Some {a} are {b}. No {b} is {c}. Must some {a} be {"outside" if bit else "inside"} {c}?',yes,no
    if f=='correction':
        return f'{a} sent {b} to {c}. Correction: {e}, not {c}, was the destination. Who received {b}?',e,c
    if f=='entailment':
        return f'{a} lent {b} a book until {c} arrived. Who borrowed it?',b,a
    if f=='alternation':
        return f'Steps alternate +{x} and -{y}. {z}, {z+x}, {z+x-y}, {z+2*x-y}, then?',z+2*x-2*y,z+3*x-y
    if f=='symmetry':
        u=''.join(r.choices('dfktrul',k=d+2))
        return f'Which completes {u} to make a palindrome?',u[::-1],u[::-1][:-1]+'z'
    if f=='mapping':
        return f'Apply the same slot permutation. {a} {b} {c} becomes {b} {c} {a}. What does {e} {a} {b} become?',f'{a} {b} {e}',f'{b} {e} {a}'
    if f=='odd_pair':
        return f'Only equal differences count. Pair {x}:{x+y}. Which matches?',f'{z}:{z+y}',f'{z}:{z+x}'
    if f=='remainder':
        return f'{x*y+z} tiles fill boxes of {x}. How many loose tiles?',z%x,(z+1)%x
    if f=='discount':
        return f'Price {100*x}. Discount {y} percent. Amount due?',x*(100-y),100*x-y
    if f=='rate':
        return f'{x} identical pumps fill {x*y} liters per minute. Liters from {z} pumps in two minutes?',2*y*z,y*z
    if f=='mean':
        return f'The mean of {x} numbers is {y}. Increase one by {x*z}. New mean?',y+z,y+x*z
    if f=='turn':
        names=['north','east','south','west']
        j=r.randrange(4)
        return f'{a} faces {names[j]} and turns right {x} quarter turns, then left {y}. Facing?',names[(j+x-y)%4],names[(j+x-y+2)%4]
    if f=='offset':
        return f'{a} is {x} east of {b}. {b} is {y} west of {c}. Signed east offset of {a} from {c}?',x-y,y-x
    if f=='reflection':
        return f'Reflect ({x},{y}) across the line x={z}. New x coordinate?',2*z-x,x
    if f=='cube':
        x=r.randint(3,30+20*d)
        return f'A cube painted on all faces is cut {x} by {x} by {x}. Unpainted small cubes?',(x-2)**3,(x-1)**3
    if f=='position':
        return f'List {s}. Value at position {i+1} counting from one?',xs[i],xs[i-1]
    if f=='update':
        return f'List {s}. Replace {xs[i]} by {x+100}. What now occupies slot {i+1} counting from one?',x+100,xs[i]
    if f=='reversal':
        return f'Reverse {s}. Which value is number {i+1} counting from one?',xs[-1-i],xs[-i]
    if f=='interleave':
        return f'Alternate queues {s} and {a} {b} {c}, starting with numbers. Fourth output?',b,xs[1]
    if f=='intervention':
        return f'{a} normally copies {b}. {b} is off. Force {a} on without changing {b}. Is {a if bit else b} on?',yes,no
    if f=='confound':
        return f'{a} raises both {b} and {c}. No other evidence. Is it established that {a if bit else b} raises {c}?',yes,no
    if f=='chain':
        return f'{a} alone powers {b}. {b} alone powers {c}. Disconnect {a}. Which loses power downstream of {b}?',c,a
    if f=='blocker':
        return f'{a} runs if and only if {b} and {c} are on. {b} is on and {c} is {"on" if bit else "off"}. Will {a} run?',yes,no
    if f=='balance':
        return f'Lever: {x} kg at {y} m left, {y} kg at {z} m right. Which side descends?',*(['left','right'] if x>z else ['right','left'])
    if f=='floating':
        return f'Object density {x}, fluid density {y}, same units. Released submerged without support. Initial motion?',*(['up','down'] if x<y else ['down','up'])
    if f=='heat':
        return f'{a} at {x} C touches {b} at {y} C. Which initially gains heat?',*([a,b] if x<y else [b,a])
    if f=='shadow':
        return f'A {x} m pole casts a {y} m shadow on level ground. Same sun, {x*z} m pole. Shadow length in meters?',y*z,x*z
    if f=='role':
        return f'{a} pilots {b}. {c} pilots {e}. Which has the same role as {a}?',c,e
    if f=='join':
        return f'{a} writes {b}. {b} inspires {c}. {e} reads {c}. Who wrote the inspiration for {c}?',a,e
    if f=='shared_neighbor':
        return f'Links run {a} to {b}, {c} to {b}, {b} to {e}. Direct destination shared by {a} and {c}?',b,e
    if f=='link':
        return f'{a} opens {b}. {c} opens {e}. Complete {b} : {a} as {e} : ?',c,b
    if f=='cipher':
        return f'In a new script each digit means one more. Decode digits {x%9}{y%9}{z%9} individually.', ''.join(str(v%9+1) for v in (x,y,z)),''.join(str(v%9) for v in (x,y,z))
    if f=='transfer':
        return f'In finance a {a} scales amounts by {x}. Apply this rule to a {y} m rope twice. Length?',y*x*x,y*x*2 if x!=2 else y*2
    if f=='recurrence':
        return f'Each new generation sums the previous two. Start {x}, {y}. Fourth generation?',x+2*y,2*x+y
    if f=='convention':
        return f'New timers wrap at {x}, displaying zero after {x-1}. Start at {y%x}. After {z} ticks?',(y+z)%x,(y+z+1)%x
    if f=='definition':
        return f'Lesson: {e} means is above. {a} {e} {b}. {b} is above {c}. Which is higher, {a} or {c}?',a,c
    if f=='mistake':
        return f'I guessed {a} added {x}. Teacher corrected me: it subtracts {x}. Apply to {y+x}.',y,y+2*x
    if f=='exception':
        return f'Lesson: all {a} ring except red ones which are silent. {b} is a {"blue" if bit else "red"} {a}. Does {b} ring?',yes,no
    if f=='extension':
        return f'Example: {a} maps {x} to {x+y}. Teacher verifies a constant addition. Map {z}.',z+y,z+x
    if f=='missing':
        return f'{a} is taller than {b} and {c} is taller than {a if bit else b}. Is the tallest uniquely determined?',yes,no
    if f=='inconsistent':
        return f'{a} finished before {b}. {b} finished before {c if bit else a} in the same race. Can both claims hold?',yes,no
    if f=='critique':
        return f'Student claims {x} times {y} equals {x*y+(1-bit)}. Is the claim correct?',yes,no
    if f=='uncertainty':
        return f'{a} weighs {x} kg. {b} weighs between {x+1 if bit else x-1} and {x+y} kg. Must {a} be lighter?',yes,no
    raise KeyError(f)

# ------------------------=
# FUNC: rows
# DESC: Keep families disjoint across partitions and balance positions in each final family.
# ------------------=
def rows():
    seen=set()
    for partition in ('dev','validation','final'):
        for j,(faculty,names) in enumerate(FAMILIES.items()):
            for h,name in enumerate(names.split() if partition=='final' else [partition+str(j)]):
                for seed in SEEDS:
                    rng=random.Random(f'{seed}/{name}')
                    sides=[(i+int(seed==SEEDS[0]))%2 for i in range(25)]
                    rng.shuffle(sides)
                    for i in range(25 if partition=='final' else 5):
                        d=i%5+1
                        for _ in range(500):
                            if partition=='final':
                                stem,x,y=task(name,rng,d)
                                if i%2:
                                    stem=stem.replace('is taller than','exceeds the height of').replace('comes before','precedes').replace('initially','at first').replace('Which','What').replace('Must ','Is it necessary that ').replace('Output?', 'What is the result?').replace('Which tag?', 'What tag?').replace('receiv'+'ed','took delivery of').replace('How many','What number of').replace('Lesson:', 'Verified example:').replace('Which','What')
                                if d>=4:
                                    stem=f'Unrelated tag {rng.randint(100,999)}. '+stem
                            else:
                                v=nonce(rng)
                                n=rng.randrange(1000)
                                stem,x,y=(f'Copy tag {v}. Which tag?',v,nonce(rng)) if partition=='dev' else (
                                    f'Code {v} ends with which letter?',v[-1],rng.choice('abcdefg'))
                            identity=stem.split('. ',1)[1] if stem.startswith('Unrelated tag ') else stem
                            if identity.lower() not in seen and str(x)!=str(y):
                                break
                        else:
                            raise ValueError(name)
                        seen.add(identity.lower())
                        a,b=(x,y) if sides[i]==0 else (y,x)
                        yield dict(split=partition,faculty=faculty,family=name,seed=seed,tier=d,
                                   stem=stem,left=str(a),right=str(b),key=sides[i],reverse=(i+25*SEEDS.index(seed))%10==(h+j)%10)
