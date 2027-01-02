"""Seeded, standalone four-choice probes. No dependency on Ariaes training data or solver."""
from itertools import permutations
from pathlib import Path
import random

FACULTIES = 'fluid verbal spatial quantitative patterns abstract deduction_induction logic_code'.split()
WORDS = """sparrow robin eagle raven swan finch falcon duck
peach plum apple pear mango cherry grape banana
drum harp piano flute violin cello trumpet guitar
copper silver iron gold zinc nickel tin lead
triangle square circle rectangle hexagon pentagon oval octagon
crimson violet blue green yellow red orange purple
lion wolf otter horse rabbit tiger goat bear
maple oak birch willow spruce cedar elm pine
hammer saw wrench drill chisel screwdriver pliers file
bus train car truck scooter taxi tram van
rose daisy tulip lily iris poppy orchid sunflower
shirt jacket coat scarf skirt glove sweater sock""".splitlines()
CLASSES = 'bird fruit instrument metal shape color mammal tree tool vehicle flower garment'.split()
NAMES = 'Nell Bram Zara Uri Gale Liv Leon Faye Ross Jade Theo Mina Oren Vera Pax Inez Sol Drew Kit Ana'.split()
SYN = """swift fast slow|quiet silent noisy|huge enormous tiny|difficult hard easy|brief short lengthy|fragile delicate sturdy|reluctant hesitant eager|ancient old modern|vacant empty occupied|wealthy rich poor|broad wide narrow|honest truthful dishonest|rapid speedy sluggish|bold brave timid|rare unusual common|calm peaceful agitated|damp moist dry|correct right wrong|glad happy sad|vital essential optional|bright luminous dim|simple easy complex|kind caring cruel|distant far near|cheap inexpensive costly|hot warm cold|strong powerful weak|wise sensible foolish|silent quiet loud|rough coarse smooth|early prompt late|clear obvious obscure|begin start end|raise lift lower|buy purchase sell|expand grow shrink|accept receive reject|repair fix damage|build construct destroy|permit allow forbid|depart leave arrive|hide conceal reveal|join unite separate|gain acquire lose|recall remember forget|open unlock close|reduce decrease increase|praise applaud criticize|admire respect despise|win triumph fail""".split('|')


# ------------------------=
# FUNC: generate
# DESC: Construct new underlying instances and balance answer positions within each faculty.
# ------------------=
def generate(seed=971042):
    rng = random.Random(seed)
    rows = []
    seen = set()
    bins = [w.split() for w in WORDS]
    for group in FACULTIES:
        slots = list(range(4))*50
        rng.shuffle(slots)
        i = 0
        while i < 200:
            family = i % 4
            a,b,c,d = rng.sample(NAMES,4)
            x,y,z = rng.sample(range(3,56),3)
            k = rng.randint(2,8)
            options = None
            if group == 'fluid':
                if family == 0:
                    q = f'Linear machine: 1 -> {k+x}, 3 -> {3*k+x}. Input {y} gives?'
                    ans = k*y+x
                elif family == 1:
                    s = ''.join(rng.sample('ABCDEFGHJKLMNPQ',5))
                    perm = rng.sample(range(5),5)
                    q = f"ABCDE becomes {''.join('ABCDE'[j] for j in perm)}. Same permutation on {s}?"
                    ans = ''.join(s[j] for j in perm)
                    options = [''.join(w) for w in rng.sample(list(permutations(s)),5)]
                elif family == 2:
                    q = f'One dax equals {k} nims. One nim equals {x} pods. Pods in {y} dax?'
                    ans = k*x*y
                else:
                    q = f'One extra weight alongside {x} identical {y}g weights. Total {x*y+z}g. Odd weight in grams?'
                    ans = z
            elif group == 'verbal':
                word,syn,ant = SYN[i//4].split()
                if family < 2:
                    q = [f'Closest meaning of {word}?',f'Opposite of {word}?'][family]
                    ans = (syn,ant)[family]
                    options = [ant if not family else syn] + rng.sample(
                        'striped wooden circular metallic coastal triangular electric musical'.split(),2)
                else:
                    g = rng.randrange(len(bins))
                    member = rng.choice(bins[g])
                    if family == 2:
                        q = f'What kind of thing is a {member}?'
                        ans,options = CLASSES[g],CLASSES
                    else:
                        q = f'Which is another {CLASSES[g]} like {member}?'
                        ans = rng.choice([v for v in bins[g] if v!=member])
                        options = [rng.choice(bins[t]) for t in range(len(bins)) if t!=g]
            elif group == 'spatial':
                if family == 0:
                    q = f'Point ({x},{y}) rotated 90 degrees clockwise about origin. New y?'
                    ans,options = -x,[x,y,-y]
                elif family == 1:
                    q = f'Reflect ({x},-{y}) across y axis. New x?'
                    ans,options = -x,[x,y,-y]
                elif family == 2:
                    q = f'Walk {x} east, {y} north, {z} west. Signed east displacement?'
                    ans = x-z
                else:
                    q = f'Block {x} by {y} by {k} painted outside, cut into unit cubes. How many unpainted?'
                    ans = (x-2)*(y-2)*(k-2)
            elif group == 'quantitative':
                if family == 0:
                    q,ans = f'What is {x*100+z} plus {y}?', x*100+z+y
                elif family == 1:
                    q,ans = f'Subtract {x} from {y*10+z}.',y*10+z-x
                elif family == 2:
                    q,ans = f'{x} tickets cost {x*k} dollars. Cost of {y} tickets at that rate?',y*k
                else:
                    q,ans = f'What is one quarter of {4*(x*10+y)}?',x*10+y
            elif group == 'patterns':
                seq = [[x+j*y for j in range(5)],[x*2**j for j in range(5)],
                       [x,y,x+y,x+2*y,2*x+3*y],[x,x+k,x+k+y,x+2*k+y,x+2*k+2*y]][family]
                q,ans = 'Continue the sequence '+' '.join(map(str,seq[:-1]))+'.',seq[-1]
            elif group == 'abstract':
                g,h,j,m = rng.sample(range(len(bins)),4)
                u,v,w,t = rng.sample(bins[g],4)
                if family == 0:
                    q,ans,options = f'{u} is to {CLASSES[g]} as {rng.choice(bins[h])} is to what?',CLASSES[h],CLASSES
                elif family == 1:
                    q,ans = f'Common category of {u}, {v} and {w}?',CLASSES[g]
                    options = CLASSES
                elif family == 2:
                    q,ans = 'Which item belongs to a different category?',rng.choice(bins[h])
                    options = [u,v,w]
                else:
                    q,ans = f'Which pair shares a category as {u} and {v} do?', ' and '.join(rng.sample(bins[h],2))
                    options = [rng.choice(bins[s])+' and '+rng.choice(bins[r]) for s,r in [(j,h),(m,j),(h,m)]]
            elif group == 'deduction_induction':
                if family < 2:
                    rel,ask = rng.choice([('taller','tallest'),('older','oldest'),('faster','fastest'),('heavier','heaviest')])
                    if family:
                        ask = dict(taller='shortest',older='youngest',faster='slowest',heavier='lightest')[rel]
                    edges = [f'{l} is {rel} than {r}' for l,r in [(a,b),(b,c),(c,d)]]
                    rng.shuffle(edges)
                    q,ans,options = '. '.join(edges)+f'. Who is {ask}?',[a,d][family], [a,b,c,d]
                elif family == 2:
                    q = f'All {a}s are {b}s. No {b}s are {c}s. One {a} exists. Which must be true?'
                    ans,options = f'No {a}s are {c}s',[f'No {a}s are {b}s',f'All {a}s are {c}s',f'Some {b}s are {c}s']
                else:
                    g = rng.randrange(len(bins))
                    sample = ', '.join(rng.sample(bins[g],3))
                    q = f'Only {sample} have been sampled. Best tentative class for another similar item?'
                    ans,options = CLASSES[g],CLASSES
            else:
                if family == 0:
                    q,ans = f'Python: x={x}; x=x*{k}; print(x+{y})',x*k+y
                elif family == 1:
                    q,ans = f'Python: len(range({x}, {x+y}, {k}))?',len(range(x,x+y,k))
                elif family == 2:
                    q,ans = f'Zero-based array of length {100*x+y}. Last valid index?',100*x+y-1
                else:
                    q,ans = f'Python: print(({x} + {y}) % {k})',(x+y)%k
            identity = q if family != 2 or group != 'abstract' else (q, *sorted([*options,ans]))
            if identity in seen:
                continue
            seen.add(identity)
            if options is None:
                # Randomize where the true value lies within a plausible arithmetic neighborhood.
                step = rng.choice([1,2,3,5,7])
                start = ans - step*rng.randrange(4)
                options = [start+step*j for j in range(4)]
            alternatives = list(dict.fromkeys(o for o in options if o!=ans))
            if group=='fluid' and family==1:
                alternatives = alternatives[:3]
            opts = rng.sample(alternatives,3)
            opts.insert(slots[i],ans)
            rows.append(dict(group=group,family=family,question=q,choices=list(map(str,opts)),key=slots[i]))
            i+=1
    rng.shuffle(rows)
    return rows


# ------------------------=
# FUNC: prompt
# DESC: Serialize only question and candidate answers with identical ordering for each engine.
# ------------------=
def prompt(row):
    return 'Choose one letter. '+row['question']+' '+' '.join(
        f'{chr(65+i)}) {v}' for i,v in enumerate(row['choices']))


if __name__=='__main__':
    items = generate()
    Path('build/ariaes').mkdir(parents=True,exist_ok=True)
    assert len({prompt(r) for r in items}) == 1600
    assert all(len(set(r['choices']))==4 for r in items)
    Path('build/ariaes/questions.txt').write_text(''.join(prompt(r)+'\n' for r in items))
