"""CPU curriculum for reasoning, concept transfer and conversational continuations."""
import json
import random
from itertools import permutations, product
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FILES = ['data/world.tsv', 'data/inquiry.tsv', 'data/exchanges.tsv']
CAPACITY = 2048


# ------------------------=
# FUNC: material
# DESC: Read the original subject, question and conversational examples.
# ------------------=
def material(name):
    for line in (ROOT / 'data' / (name + '.tsv')).read_text().splitlines():
        yield line.split('\t')


# ------------------------=
# FUNC: language
# DESC: Vary surface forms and train with the same user-turn separators used during inference.
# ------------------=
def language():
    for name, definition, example in material('world'):
        for prefix in ('what is', 'explain', 'define', 'describe', 'what exactly is',
                       'can you explain', 'could you explain', 'how would you explain',
                       'tell me about', 'please explain', 'help me understand',
                       'in simple terms explain', 'what do you mean by', 'teach me about'):
            yield 'train', 'world', prefix+' '+name, definition
        yield 'val', 'world', 'please describe '+name, definition
    for name, _, example in list(material('world')) + list(material('dialogue')):
        for start, follow in product(('', 'explain ', 'what is ', 'tell me about '),
                                     ('give me an example', 'can you give an example', 'show me an example',
                                      'give me a concrete example', 'how does that work', 'for example')):
            yield 'train', 'illustrate', start+name+' then '+follow, example
        yield 'val', 'illustrate', 'describe '+name+' then give an example', example
    for questions, answer in material('inquiry'):
        for prefix, q in product(('', 'please ', 'hey ', 'ariaes ', 'so ', 'well '), questions.split('|')):
            yield 'train', 'inquiry', prefix+q, answer
    for first, a, second, b, third, c in material('exchanges'):
        for q in first.split('|'):
            for prefix in ('', 'well ', 'hey ', 'honestly ', 'ariaes ', 'so '):
                yield 'train', 'conversation', prefix+q, a
            for r in second.split('|'):
                yield 'train', 'conversation', q+' then '+r, b
                for t in third.split('|'):
                    yield 'train', 'conversation', q+' then '+r+' then '+t, c


# ------------------------=
# FUNC: reasoning
# DESC: Learn changing locations, transitive order, counting and sequences from independent combinations.
# ------------------=
def reasoning():
    rng = random.Random(917)
    locations = 'drawer shelf desk bag box car kitchen garden bedroom garage cabinet table'.split()
    for obj, (a,b) in product('key book coin hat cup ball'.split(), permutations(locations,2)):
        for who, pronoun in [('ada','she'),('ben','he'),('mia','she')]:
            q = f'{who} put the {obj} in the {a} then {pronoun} moved it to the {b} where is the {obj}'
            yield 'val' if who=='mia' and obj=='hat' else 'train', 'location',q,b
    for a,b in product(range(1,41),range(1,31)):
        for noun in ('cards','coins','books','apples'):
            if b<a:
                q=f'there are {a} {noun} and i give away {b} how many remain'
                yield 'val' if noun=='apples' else 'train','less',q,str(a-b)
        if a>20 or b>20:
            for noun in ('books','coins','pens'):
                yield 'train','stories',f'i have {a} {noun} and get {b} more how many do i have',str(a+b)
        for prefix in ('what is','calculate'):
            yield 'val' if (a*31+b)%17==0 else 'train','addition',f'{prefix} {a} plus {b}',str(a+b)
    for first,step in product(range(1,41),range(1,10)):
        for prefix in ('what comes next in','continue the sequence','what number follows'):
            yield ('val' if (first+step)%11==0 else 'train'),'series',f'{prefix} {first} {first+step} {first+2*step}',str(first+3*step)
    names='ada ben cleo dan eve finn gia hugo iris jay kai leah max nora omar pia'.split()
    for a,b,c in permutations(names,3):
        rel,query=rng.choice([('older','oldest'),('taller','tallest')])
        x,y=f'{a} is {rel} than {b}',f'{b} is {rel} than {c}'
        if rng.randrange(2):
            x,y=y,x
        yield 'train','order',f'if {x} and {y} who is {query}',a


# ------------------------=
# FUNC: augment
# DESC: Exclude benchmark inputs and every transfer split before fitting or encoding the new vocabulary.
# ------------------=
def augment(rows, words, contrast=False):
    reserved=set()
    for suite in ('transfer','scenarios'):
        for scenario in json.loads((ROOT / 'bench' / (suite+'.json')).read_text()):
            history=[]
            for pair in scenario:
                history.append(pair[0])
                reserved.add(tuple(words(pair[0],True)))
                reserved.add(tuple(words(' then '.join(history),True)))
    old={tuple(words(p,True)) for _,g,p,_ in rows if g!='image'}
    new=list(language())+list(reasoning())
    if contrast:
        new.extend(contrasts())
    withheld={tuple(words(p,True)) for s,_,p,_ in new if s=='val'}
    for row in new:
        split,_,q,_=row
        key=tuple(words(q,True))
        if key in reserved or key in old or (split=='train' and key in withheld):
            continue
        rows.append(row)
        old.add(key)


# ------------------------=
# FUNC: contrasts
# DESC: Change only the question on a shared pair of premises. Hold out whole name sets for inverse queries.
# ------------------=
def contrasts():
    names='ada ben cleo dan eve finn gia hugo iris jay kai leah max nora omar pia'.split()
    rng=random.Random(358)
    for a,b,c in permutations(names,3):
        if set((a,b,c)) <= set('ada eve finn iris max nora'.split()) or set((a,b,c)) <= set('ben cleo gia hugo jay pia'.split()):
            continue
        rel,high,low=rng.choice([('older','oldest','youngest'),('taller','tallest','shortest')])
        left,right=f'{a} is {rel} than {b}',f'{b} is {rel} than {c}'
        if rng.randrange(2):
            left,right=right,left
        prefix=rng.choice(['','if '])+left+' and '+right+' who is '
        for query,answer in ((high,a),(low,c)):
            yield 'train','contrast',prefix+query,answer
    for a,b in product(range(1,61),range(1,21)):
        for noun in ('buttons','stamps','pears'):
            yield 'train','wide',f'i have {a} {noun} and get {b} more how many do i have',str(a+b)
        if b<10 and (a+b)%11:
            for prefix in ('what number comes next','complete the pattern','continue'):
                yield 'train','series',f'{prefix} {a} {a+b} {a+2*b}',str(a+3*b)
    for first,a,second,b,third,c in material('exchanges'):
        for q in first.split('|'):
            for extra in (' today',' at the moment',' right now',' again',' this morning'):
                yield 'train','conversation',q+extra,a
        for q,r in product(first.split('|'),second.split('|')):
            for next_q in ('what now','and then','what do you suggest'):
                yield 'train','conversation',q+' then '+r+' then '+next_q,c
