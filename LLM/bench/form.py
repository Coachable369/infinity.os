"""Independent, seeded stimulus construction. This module never imports training data."""
import hashlib
import json
import random
from pathlib import Path
from PIL import Image, ImageOps

END = ' A) Yes B) No. Answer A or B.'
ROUNDS = 32
POLICY = dict(seconds=120,items=133,warmup=3,spans=[3,4,5,6,7,8],repeats=4,
              gate='both modes, every domain and retained suite, no point loss',target=145)
PAIRS = """quick swift
unhappy miserable
simple effortless
large huge
reply respond
small tiny
frightened scared
mistake blunder
remain stay
defend guard
intend aim
allow permit
receive obtain
loyal devoted
careful wary
courageous bold
honest sincere
diminish decrease
precious valuable
find discover
forecast predict
usual frequent
depart exit
want wish
inspect study
polite respectful
strong powerful
ancient aged
calm tranquil
start begin
mend repair
aid assist"""
CATEGORIES = ('red pink black green white blue yellow purple', 'circle square triangle heart star diamond ring moon',
              'north east west south', 'march april june july august october december january',
              'car bus train truck bicycle boat plane taxi','cat tiger horse dog cow bear rabbit lion',
              'hammer drill saw pliers screwdriver wrench chisel axe','rice pizza bread cake cheese pasta soup salad')

# ------------------------=
# FUNC: seal
# DESC: Bind protocol, question order and numeric keys with a canonical encoding.
# ------------------=
def seal(data):
    return hashlib.sha256(json.dumps(data,sort_keys=True,separators=(',',':')).encode()).hexdigest()

# ------------------------=
# FUNC: visual
# DESC: Compare decoded grayscale pixel fields, without access to the generating transformation.
# ------------------=
def visual(left,right):
    return any(left.rotate(a).tobytes()==right.tobytes() for a in range(0,360,90))

# ------------------------=
# FUNC: raster
# DESC: Serialize every occupancy pixel in row-major order for both text-only model front ends.
# ------------------=
def raster(im):
    data = im.tobytes()
    if im.size!=(6,6) or im.mode!='L' or set(data)!={0,255}:
        raise ValueError('invalid pixel field')
    return '/'.join(''.join(str(v//255) for v in data[i:i+6]) for i in range(0,36,6))

# ------------------------=
# FUNC: form
# DESC: Construct contrast pairs, independent delayed probes and a symbol-substitution sheet.
# ------------------=
def form(seed,folder,alternate=False):
    folder = Path(folder)
    folder.mkdir(parents=True,exist_ok=True)
    rng = random.Random(seed)
    items = []
    if alternate:
        # Separate lexical sample, prompts, and item instances. The latent task families remain shared.
        pairs = [r.split() for r in ALTERNATE.splitlines()]
    else:
        pairs = [r.split() for r in PAIRS.splitlines()]
    groups = [x.split() for x in CATEGORIES]
    used = set()
    for i,(a,b) in enumerate(pairs):
        for c in [b,pairs[(i+11)%len(pairs)][1]]:
            items.append(('similarity',f'Is the meaning of {a} similar to {c}?'+END,int(c==b)))
        category = groups[i%len(groups)]
        while True:
            x,y = rng.sample(category,2)
            z = rng.choice(groups[(i+3)%len(groups)])
            if (x,y) not in used and (x,z) not in used:
                used.update(((x,y),(x,z)))
                break
        for c in [y,z]:
            items.append(('concept',f'Are {x} and {c} the same type of thing?'+END,int(c==y)))
        # Each pair demonstrates a fresh permutation on a different alphabet.
        a,b,c,d,e,f = rng.sample('abcdefghijklmnopqrstuvwxyz',6)
        order = rng.choice([(1,2,0),(2,0,1),(0,2,1),(2,1,0),(1,0,2)])
        result = ' '.join((a,b,c)[k] for k in order)
        wrong = list(order)
        j,k = rng.sample(range(3),2)
        wrong[j],wrong[k] = wrong[k],wrong[j]
        for v in [order,tuple(wrong)]:
            proposal = ' '.join((d,e,f)[k] for k in v)
            items.append(('fluid',f'If {a} {b} {c} becomes {result} then {d} {e} {f} becomes {proposal}?'+END,int(v==order)))
        while True:
            im = Image.new('L',(6,6))
            x,y = rng.randrange(1,5),rng.randrange(1,5)
            for _ in range(32):
                im.putpixel((x,y),255)
                dx,dy = rng.choice([(1,0),(-1,0),(0,1),(0,-1)])
                x,y = max(0,min(5,x+dx)),max(0,min(5,y+dy))
            if not visual(im,ImageOps.mirror(im)) and len({raster(im.rotate(t)) for t in range(0,360,90)})==4:
                break
        defpath = folder/f'{i}-source.png'
        im.save(defpath)
        left = Image.open(defpath).convert('L')
        for j,other in enumerate([im,ImageOps.mirror(im)]):
            path = folder/f'{i}-{j}.png'
            other.rotate(rng.choice([90,180,270])).save(path)
            right = Image.open(path).convert('L')
            q = 'Same shape after rotation? '+raster(left)+' vs '+raster(right)+'?'+END
            items.append(('rotation',q,int(visual(left,right))))
    if alternate:
        for i,(domain,q,key) in enumerate(items):
            q = q.replace('same type of thing','same kind of thing').replace('Same shape','Identical figure')
            q = q.replace(' becomes ',' to ').replace(' then ',' and ')
            items[i] = domain,q,key
    rng.shuffle(items)
    memory = []
    for n in POLICY['spans']:
        for _ in range(POLICY['repeats']):
            digits = rng.sample('0123456789',n)
            study = 'Remember digits '+' '.join(digits)
            delay = 'Wait. '+ ' '.join(rng.choices('abcdefghijklmnopqrstuvwxyz',k=5))
            memory.append((study,delay,[f'Now which number at {i+1}?' for i in range(n)],list(map(int,digits))))
    letters = rng.sample('abcdefghi',9)
    speed = []
    for i in range(POLICY['items']+POLICY['warmup']):
        n = rng.randint(1,9)
        speed.append(('Code '+' '.join(f'{j+1} {v}' for j,v in enumerate(letters))+f'. Which letter for {n}?',ord(letters[n-1])-97))
    result = dict(policy=POLICY,seed=seed,items=items,memory=memory,speed=speed)
    if len({q for _,q,_ in items})!=len(items):
        raise ValueError('duplicate questions')
    return result

SEED = 9161386105270171174
LOCK = '5058ccc636acc276464e1a964d49ded812bfe503848cad579da4242ff366be69'

# ------------------------=
# FUNC: locked
# DESC: Reject changed stimuli, keys, budgets, ordering or scoring policy.
# ------------------=
def locked(folder):
    sheet = form(SEED,folder)
    if seal(sheet)!=LOCK:
        raise ValueError('assessment changed')
    return sheet

ALTERNATE = '''speak talk
famous renowned
important essential
furious mad
silent hushed
glad joyful
uncommon scarce
brave bold
real genuine
plentiful ample
finish complete
truthful sincere
brief concise
consider ponder
select pick
difficult tough
gift present
correct accurate
reveal disclose
purchase acquire
decline refuse
helpful useful
fortunate lucky
collect assemble
expand enlarge
observe notice
conceal disguise
stone pebble
clever intelligent
road route
chilly frosty
rapid brisk'''
