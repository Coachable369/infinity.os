"""Original project-specific examples. No private user files, downloads or pretrained weights."""
from itertools import product
from pathlib import Path
import re
import numpy as np

ROOT = Path(__file__).resolve().parent
COLORS = dict(red=(248, 64, 79), orange=(255, 139, 46), yellow=(255, 220, 60),
              green=(53, 219, 117), cyan=(34, 215, 240), blue=(48, 120, 255),
              purple=(171, 97, 255), pink=(249, 110, 187), white=(235, 242, 255))
SHAPES = ('circle', 'square', 'triangle', 'diamond', 'heart', 'star', 'ring', 'moon')
SIDE = 48

# ------------------------=
# FUNC: masks
# DESC: Produce supersampled silhouette targets for training only. The kernel has no shape templates.
# ------------------=
def masks():
    a = (np.arange(SIDE*4)+.5)/(SIDE*2)-1
    x, y = np.meshgrid(a, -a)
    r = np.hypot(x, y)
    angle = np.arctan2(x, y)
    theta = np.abs((angle + np.pi/5) % (np.pi*2/5) - np.pi/5)
    heart = ((x/.62)**2 + ((y+.10)/.62)**2-1)**3 - (x/.62)**2*((y+.10)/.62)**3
    silhouettes = [r < .72, np.maximum(abs(x), abs(y)) < .65,
        (y > -.58) & (y < .82 - abs(x)*1.8), abs(x)+abs(y)<.85,
        heart < 0, r*(np.cos(theta)+np.sin(theta)*1.72)<.86, (r<.75)&(r>.45),
        (r<.76)&(np.hypot(x-.32,y-.19)>.62)]
    return np.array([s.reshape(SIDE,4,SIDE,4).mean((1,3)).flatten() for s in silhouettes], dtype='float32')

# ------------------------=
# FUNC: questions
# DESC: Separate paraphrases by wording, keeping one independent form per topic for validation.
# ------------------=
def questions():
    for line in (ROOT/'data/guide.tsv').read_text().splitlines():
        group, prompts, answer = line.split('\t')
        forms = prompts.split('|')
        for i, phrase in enumerate(forms):
            if i == len(forms)-1:
                yield 'val', group, phrase, answer
                continue
            prefixes = ['','please ','infinity ','ariaes ','hey '] if group == 'chat' else [
                '', 'how do i ', 'please ', 'how can i ', 'how to ', 'can you help me ', 'where do i ',
                'i want to ', 'show me how to ', 'what is the shortcut to ', 'in infinityos how do i ']
            for prefix in prefixes:
                yield 'train', group, prefix + phrase, answer
            for suffix in (' please', ' now', ' on infinityos'):
                yield 'train', group, phrase + suffix, answer

# ------------------------=
# FUNC: examples
# DESC: Compose language, arithmetic, code and image tasks with disjoint validation inputs.
# ------------------=
def examples():
    yield from questions()
    for lang in ('python','c'):
        for name, expr, words in [
            ('add','a + b','add|add two numbers|sum two numbers|addition|sum'),
            ('subtract','a - b','subtract|subtract two numbers|subtraction|difference'),
            ('multiply','a * b','multiply|multiply two numbers|multiplication|product'),
            ('maximum','a if a > b else b' if lang=='python' else 'a > b ? a : b','max|maximum|larger of two numbers|find the maximum'),
            ('minimum','a if a < b else b' if lang=='python' else 'a < b ? a : b','min|minimum|smaller of two numbers|find the minimum'),
            ('square','a * a','square|square a number|squaring'),
            ('cube','a * a * a','cube|cube a number|cubing'),
            ('is_even','a % 2 == 0','check if a number is even|check even|is even|test even numbers'),
            ('double_value','a * 2','double|double a number|doubling'),
            ('hello','','hello world|print hello world|hello|say hello|hello world program')]:
            args = ['a','b'] if re.search(r'\bb\b',expr) else ['a']
            if lang == 'python':
                code = f"def {name}({', '.join(args)}):\n    return {expr}" if expr else 'print("Hello, world!")'
            else:
                code = ("int "+name+"("+", ".join("int "+a for a in args)+") {\n    return "+expr+";\n}") if expr else '#include <stdio.h>\nint main(void) {\n    puts("Hello, world!");\n    return 0;\n}'
            for op in words.split('|'):
                for pattern in ['{l} {o}', 'write {o} in {l}', 'write a {l} function to {o}',
                    'generate {l} code for {o}', '{l} function for {o}', 'code {l} {o}',
                    'show me {o} in {l}', 'write {l} code to {o}', 'create a {l} program to {o}',
                    '{o} in {l}', 'give me a {l} example of {o}', 'write a {o} function in {l}',
                    'make a {l} {o} function', 'can you write {o} in {l}', 'write {l} {o}']:
                    yield 'train', 'code', pattern.format(l=lang,o=op), code
            yield 'val', 'code', f'please show {lang} code for {words.split("|")[1]}', code
        for n in range(1,51):
            for verb in ['print','count to','print numbers from 1 to','count from 1 to','loop from 1 to']:
                code = (f'for i in range(1, {n} + 1):\n    print(i)' if lang=='python' else
                        '#include <stdio.h>\nint main(void) {\n    for (int i = 1; i <= '+str(n)+'; ++i) printf("%d\\n", i);\n    return 0;\n}')
                if verb == 'print':
                    code = f'print({n})' if lang=='python' else '#include <stdio.h>\nint main(void) {\n    printf("%d\\n", '+str(n)+');\n    return 0;\n}'
                for p in [f'{lang} {verb} {n}', f'{verb} {n} in {lang}', f'write {lang} code to {verb} {n}']:
                    yield 'val' if n in (17,34) else 'train','code',p,code
    for i,j in product(range(10),repeat=2):
        for op,word,v in [('+','plus',i+j),('-','minus',i-j),('*','times',i*j)]:
            for pattern in [f'{i} {op} {j}',f'what is {i} {op} {j}',f'what is {i} {word} {j}',f'{i} {word} {j}', f'calculate {i} {op} {j}']:
                yield 'train','math',pattern,str(v)
            yield 'val','math',f'please calculate {i} {op} {j}',str(v)
    for ci,color in enumerate(COLORS):
        for si,shape in enumerate(SHAPES):
            for phrase in ['a {} {}','{} {}','a bright {} {}','a {} {} on dark blue','a small {} {}',
                           'a simple {} {}','a glowing {} {}','one {} {}','a {} {} icon','a {} {} please']:
                yield 'val' if (ci*3+si)%9==0 else 'train','image',phrase.format(color,shape),(si,ci)

# ------------------------=
# FUNC: words
# DESC: Match the native ASCII lexer exactly, stripping only terminal punctuation from prompts.
# ------------------=
def words(text, prompt=False):
    # The published token table is sorted. Preserve its IDs when replaying
    # training or continuing a checkpoint with the renamed identity.
    text = re.sub(r'\bAriaes\b', 'Orbit', text)
    text = re.sub(r'\bariaes\b', 'orbit', text)
    if prompt:
        return re.findall(r'[a-z]+|[0-9]|[^a-z0-9\s?!. ,]',text.lower())
    return re.findall(r'[A-Za-z]+|[0-9]| +|[^A-Za-z0-9 ]',text)
