"""Exact numerical composition over closed, request-local quantities. No answer choices."""
import ast
from fractions import Fraction as Q
import re

NUM=r'-?\d+'
WORD=r'[a-z][a-z0-9_-]*'
CARD=dict(zip('zero one two three four five six seven eight nine ten eleven twelve'.split(),range(13)))
ORD='first second third fourth fifth sixth seventh eighth ninth tenth'.split()


# ------------------------=
# FUNC: number
# DESC: Read a bounded integer literal or cardinal.
# ------------------=
def number(word):
    return CARD[word] if word in CARD else int(word)


# ------------------------=
# FUNC: expression
# DESC: Reduce a small arithmetic or propositional tree without executing Python.
# ------------------=
def expression(s):
    s=s.removesuffix(' is').removesuffix('=').strip()
    if len(s)>512 or not re.fullmatch(r'(?:\d|[ ()+*-]|true|false|and|or|not)+',s) or '**' in s:
        return
    root=ast.parse(s,mode='eval').body
    if sum(1 for _ in ast.walk(root))>192:
        return
    if isinstance(root,(ast.BinOp,ast.UnaryOp,ast.BoolOp,ast.Name,ast.Constant)):
        return reduce_tree(root)


# ------------------------=
# FUNC: reduce_tree
# DESC: Keep truth values and numbers disjoint even under negation.
# ------------------=
def reduce_tree(node):
    if isinstance(node,ast.Constant) and type(node.value) is int:
        return node.value
    if isinstance(node,ast.Name) and node.id in ('true','false'):
        return node.id=='true'
    if isinstance(node,ast.UnaryOp):
        v=reduce_tree(node.operand)
        if type(v) is bool and isinstance(node.op,ast.Not):
            return not v
        if type(v) is int and isinstance(node.op,(ast.USub,ast.UAdd)):
            return -v if isinstance(node.op,ast.USub) else v
    if isinstance(node,ast.BoolOp):
        values=[reduce_tree(n) for n in node.values]
        if all(type(v) is bool for v in values):
            return (all if isinstance(node.op,ast.And) else any)(values)
    if isinstance(node,ast.BinOp):
        x,y=reduce_tree(node.left),reduce_tree(node.right)
        if type(x) is type(y) is int:
            if isinstance(node.op,ast.Add):
                return x+y
            if isinstance(node.op,ast.Sub):
                return x-y
            if isinstance(node.op,ast.Mult):
                return x*y
    raise ValueError('unsupported expression')


# ------------------------=
# FUNC: transform
# DESC: Translate a single operation into its exact slope and intercept.
# ------------------=
def transform(step):
    if m:=re.fullmatch(r'(add|subtract)s? (-?\d+)(?: (?:to|from) (?:its |the )?input)?',step):
        return Q(1),Q(m[2])*(1 if m[1]=='add' else -1)
    if m:=re.fullmatch(r'(multipl(?:y|ies)|divides?|scales?)(?: (?:its |the )?(?:input|amounts|it|result))? by (-?\d+)',step):
        return (1/Q(m[2]) if m[1].startswith('div') else Q(m[2])),0
    if m:=re.fullmatch(r'(double|triple|halve)s?(?: (?:it|the sum|the difference|the result))?',step):
        return {'double':2,'triple':3,'halve':Q(1,2)}[m[1]],0
    raise ValueError('unbound step')


# ------------------------=
# FUNC: affine
# DESC: Compose exact maps, explicitly distinguishing forward queries from inversion.
# ------------------=
def affine(parts):
    a,b=Q(1),Q(0)
    x=y=example=guess=None
    steps=0
    for line in parts:
        if line in ('result','what is the result','what value remains','output','length','input','what was the input'):
            continue
        if m:=re.fullmatch(r'(?:input|start with|map|apply to|output|its output is) (-?\d+)',line):
            if 'output' in line:
                if y is not None: return
                y=Q(m[1])
            else:
                if x is not None: return
                x=Q(m[1])
            continue
        if m:=re.fullmatch(rf'apply (?:this |the )?rule to (?:an? )?({NUM})(?: {WORD} {WORD})? (twice|thrice|\d+ times)',line):
            if x is not None or not steps: return
            x=Q(m[1])
            n={'twice':2,'thrice':3}.get(m[2]) or int(m[2].split()[0])
            if not 1<=n<=12: return
            for _ in range(n-1):
                x=a*x+b
            continue
        if m:=re.fullmatch(rf'(?:example: )?{WORD} maps ({NUM}) to ({NUM})',line):
            if example or steps: return
            example=(Q(m[1]),Q(m[2]))
            continue
        if example:
            if not re.fullmatch(r'(?:teacher verifies |assume )?(?:a )?constant (addition|multiplier)',line):
                return
            u,v=example
            line=f'add {v-u}' if line.endswith('addition') else f'multiply by {v/u}'
            example=None
        if re.fullmatch(rf'i guessed {WORD} (?:added|subtracted) {NUM}',line):
            if guess: return
            guess=True
            continue
        if guess:
            if not line.startswith('teacher corrected me: it '): return
            line=line.removeprefix('teacher corrected me: it ')
            guess=None
        line=re.sub(rf'^(?:rule: |(?:in {WORD} )?(?:an? )?{WORD} (?=adds |subtracts |multiplies |scales |divides |doubles |triples )|finally )','',line)
        for step in re.split(r',? (?:and )?then |, ',line):
            k,c=transform(step)
            a,b=k*a,k*b+c
            steps+=1
            if steps>12: return
    if parts[-1] in ('input','what was the input') and y is None: return
    if parts[-1] in ('output','result','what is the result','what value remains','length') and x is None: return
    if steps and not guess and not example and ((x is None)!=(y is None)):
        return a*x+b if x is not None else (y-b)/a


# ------------------------=
# FUNC: quantities
# DESC: Evaluate conservation of totals, rates, discrete counts and periodic systems.
# ------------------=
def quantities(s):
    match=re.fullmatch
    if m:=match(rf'(?:we have )?(\d+) ({WORD})(?: fill {WORD} of (\d+)|\. each {WORD} holds (\d+) \2)\. how many (?:loose \2|\2 are left over(?: after filling as many {WORD} as possible)?)',s):
        return int(m[1])%int(m[3] or m[4])
    if m:=match(rf'the (?:mean|average) of (\d+) {WORD} is ({NUM})\. (increase|decrease) (?:one|1) by ({NUM})\. (?:what is the )?new (?:mean|average)',s):
        return Q(m[2])+Q(m[4])/int(m[1])*(1 if m[3]=='increase' else -1)
    if m:=match(rf'the (?:mean|average) of (\d+) {WORD} is ({NUM})\. one {WORD} (increases|decreases) by ({NUM})\. (?:what is the )?new (?:mean|average)',s):
        return Q(m[2])+Q(m[4])/int(m[1])*(1 if m[3]=='increases' else -1)
    if m:=match(r'price (\d+)\. (discount|markup) (\d+) percent\. (amount due|new price)',s):
        return Q(m[1])*(1+(-1 if m[2]=='discount' else 1)*Q(m[3])/100)
    if m:=match(rf'(\d+) identical ({WORD}) {WORD} (\d+) ({WORD}) per ({WORD})\. \4 from (\d+) \2 in ({WORD}|\d+) \5s?',s):
        return Q(m[3])*int(m[6])*number(m[7])/int(m[1])
    if m:=match(rf'(?:{WORD} claims )?({NUM}) (times|plus|minus) ({NUM}) equals ({NUM})\. is (?:the claim|that) correct',s):
        x,y=int(m[1]),int(m[3])
        return {'times':x*y,'plus':x+y,'minus':x-y}[m[2]]==int(m[4])
    if m:=match(rf'(?:new )?{WORD} wrap at (\d+), displaying zero after (\d+)\. start at (\d+)\. after (\d+) {WORD}',s):
        n,last,x,t=map(int,m.groups())
        if last==n-1 and x<n: return (x+t)%n
    if m:=match(rf'each (?:new )?({WORD}) sums the previous two\. start ({NUM}), ({NUM})\. ({WORD}) \1',s):
        x,y=int(m[2]),int(m[3])
        for _ in range(ORD.index(m[4])):
            x,y=y,x+y
        return x
    if m:=match(r'steps alternate ([+-]\d+) and ([+-]\d+)\. ([-\d, ]+), then',s):
        diffs=[int(m[1]),int(m[2])]
        seq=list(map(int,m[3].split(',')))
        if all(y-x==diffs[i%2] for i,(x,y) in enumerate(zip(seq,seq[1:]))):
            return seq[-1]+diffs[(len(seq)-1)%2]
    if m:=match(rf'in a new {WORD} each digit means one (more|less)\. decode digits (\d+) individually',s):
        vals=[int(c)+(1 if m[1]=='more' else -1) for c in m[2]]
        if all(0<=n<=9 for n in vals):
            return ''.join(map(str,vals))


# ------------------------=
# FUNC: physical
# DESC: Apply explicit geometric, thermal, buoyancy and torque constraints in common units.
# ------------------=
def physical(s):
    if m:=re.fullmatch(r'reflect \((-?\d+), ?(-?\d+)\) across (?:the line )?([xy])=(-?\d+)\. new ([xy]) coordinate',s):
        x=int(m[1 if m[5]=='x' else 2])
        return 2*int(m[4])-x if m[3]==m[5] else x
    if m:=re.fullmatch(r'a (?:cube|block|cuboid) painted on all faces is cut (\d+) by (\d+) by (\d+)\. unpainted small (?:cubes|blocks)',s):
        x,y,z=[max(0,int(n)-2) for n in m.groups()]
        return x*y*z
    if m:=re.fullmatch(rf'(?:lever|balance): (.+)\. which side descends',s):
        torque=0
        for term in m[1].split(', '):
            item=re.fullmatch(r'(\d+) kg at (\d+) m (left|right)',term)
            if not item: return
            torque+=int(item[1])*int(item[2])*(1 if item[3]=='right' else -1)
        return 'right' if torque>0 else 'left' if torque<0 else 'neither'
    if m:=re.fullmatch(r'object density (\d+), fluid density (\d+), same units\. released submerged without support\. initial motion',s):
        x,y=int(m[1]),int(m[2])
        if x and y and x!=y: return 'up' if x<y else 'down'
    if m:=re.fullmatch(rf'({WORD}) at ({NUM}) (?:c|degrees celsius) (?:touches|is in contact with) ({WORD}) at ({NUM}) (?:c|degrees celsius)\. which (?:object )?(?:initially |will )?(gains heat|cool down)',s):
        if m[1]!=m[3] and int(m[2])!=int(m[4]):
            return m[1] if (int(m[2])<int(m[4]))==(m[5]=='gains heat') else m[3]
    if m:=re.fullmatch(rf'a (\d+) m {WORD} (?:casts a|has a shadow of) (\d+) m(?: shadow)?(?: on level ground)?\. (?:same sun, (\d+) m {WORD}\. shadow length in meters|at the same sun angle on flat ground, how long is the shadow of a (\d+) m {WORD})',s):
        return Q(m[2])*int(m[3] or m[4])/int(m[1])
