"""Evaluation-only annotations and independent consistency checks. Never imported by a reader."""
from itertools import product,permutations
import re
from qa21_freeze import separate,require

LEVELS=('original','vocabulary','roles','relations','knowledge','strategy')

# ------------------------=
# FUNC: parse
# DESC: Bind literal observations from the stem alone, ignoring answer order, position and key.
# ------------------=
def parse(q):
    s=separate(q)[0]
    if s.startswith('Every '):
        a,b,c,n=re.fullmatch(r'Every (.) is a (.)\. Only a (.) can be a \2\. Item (\d+) is not a \3\. What follows\?',s).groups()
        return 'conditional',(a,b,c,n)
    if s.startswith('Process '):
        return 'schedule',re.fullmatch(r'Process (.) before (.) and (.) after (.)\. \2 is last\. \4 must follow \1\. Which schedule works\?',s).groups()
    if s.startswith('Tank '):
        return 'analogy',re.fullmatch(r'Tank (.) feeds (.) and (.)\. Only \3 feeds (.)\. In a matching network (\d+) feeds (\d+) and (\d+), and only \7 feeds (\d+)\. Which node corresponds to \3\?',s).groups()
    if s.startswith('A marker'):
        return 'spatial',re.fullmatch(r'A marker starts at \((\d+),(\d+)\)\. Reflect across the horizontal axis then rotate 90 degrees counterclockwise around the origin\. Where is it\?',s).groups()
    if s.startswith('A press'):
        return 'algebra',re.fullmatch(r'A press maps x to (\d+) minus twice x\. It is used twice on (\d+)\. What remains\?',s).groups()
    return 'switch',re.fullmatch(r'Lamp (\d+) starts off\. Toggle once for each adjacent change in ([01]+)\. Final state\?',s).groups()

# ------------------------=
# FUNC: arcs
# DESC: Express the given split and continuation with no cross-graph assignments.
# ------------------=
def arcs(nodes):
    a,b,c,d=nodes
    return {(a,b),(a,c),(c,d)}

# ------------------------=
# FUNC: order
# DESC: Enumerate the explicit precedence constraints including the terminal event.
# ------------------=
def order(v):
    a,b,c,d=v
    return [(a,b),(d,c),(a,d),(c,b),(d,b)]

# ------------------------=
# FUNC: check
# DESC: Independently derive a unique result by model enumeration, direct simulation or graph isomorphism.
# ------------------=
def check(q):
    name,v=parse(q)
    if name=='conditional':
        possible={x for x,y,z in product((False,True),repeat=3) if (not x or y) and (not y or z) and not z}
        require(len(possible)==1)
        return 'it is '+('' if possible.pop() else 'not ')+'an '+v[0]+'.'
    if name=='schedule':
        valid=[''.join(p) for p in permutations(v) if all(p.index(x)<p.index(y) for x,y in order(v))]
        require(len(valid)==1)
        return valid[0]
    if name=='analogy':
        valid=[p[2] for p in permutations(v[4:]) if arcs(p)==arcs(v[4:])]
        require(len(valid)==1)
        return valid[0]
    if name=='spatial':
        point=complex(*map(int,v)).conjugate()*1j
        return str((int(point.real),int(point.imag)))
    if name=='algebra':
        n,x=map(int,v)
        for _ in range(2):
            x=n-(x+x)
        return str(x)
    bits=v[1]
    state=False
    for x,y in zip(bits,bits[1:]):
        if x!=y:
            state=not state
    return 'on' if state else 'off'

# ------------------------=
# FUNC: annotations
# DESC: Supply cumulative semantics as in-context glosses, roles, edges, principles and methods.
# ------------------=
def annotations(q):
    name,v=parse(q)
    if name=='conditional':
        a,b,c,n=v
        return ('Only means required.',
            f'Item {n}. Classes {a} {b} {c}.',
            f'{a} implies {b}. {b} implies {c}. Item {n} lacks {c}.',
            'A necessary condition must hold for every member.',
            'Assume membership. Follow implications and check for conflict.')
    if name=='schedule':
        a,b,c,d=v
        return ('A schedule is a time sequence. Follow means come after.',
            f'Four tasks {a} {b} {c} {d}. End task {b}.',
            f'{a} before {b}. {d} before {c}. {a} before {d}.',
            'Earlier tasks must have smaller positions.',
            'Check each proposed sequence against every constraint.')
    if name=='analogy':
        a,b,c,d,n,h,m,k=v
        return ('Feeds means supplies. Corresponds means matches.',
            f'Source letters. Target numbers. Query {c}.',
            f'Edges {a}>{b} {a}>{c} {c}>{d} and {n}>{h} {n}>{m} {m}>{k}.',
            'Preserve directed links bijectively.',
            'Compare incoming and outgoing counts for each node.')
    if name=='spatial':
        n,m=v
        return ('Reflect means mirror. Counterclockwise means a left turn.',
            f'Point x {n} y {m}. Center zero. Mirror line x axis.',
            'First mirror across x axis. Then turn left one quarter.',
            'Mirror changes the sign of height. Left maps east to north and north to west.',
            'Transform each component in sequence. Keep intermediate signs.')
    if name=='algebra':
        n,m=v
        return ('Twice means two times.',
            f'Input {m}. Constant {n}. Two uses of the same function.',
            f'f(x)={n}-2*x. Output f(f({m})).',
            'For repeated use the first output is the next input.',
            'Evaluate inner expression then substitute and simplify.')
    n,bits=v
    return ('Toggle means switch state. Adjacent means next to each other.',
        f'Lamp id {n}. Input {bits}. Initial state off.',
        'Compare each bit to the next. Switch on unequal pairs only.',
        'Two switches cancel each other.',
        'Count changes. Apply that many switches to the initial state.')

# ------------------------=
# FUNC: stage
# DESC: Append supporting information before the original question while leaving alternatives identical.
# ------------------=
def stage(q,level):
    if not level:
        return q
    stem,opts=q.split(' A) ')
    facts,question=stem.rsplit('. ',1)
    return facts+'. '+' '.join(annotations(q)[:level])+' '+question+' A) '+opts

# ------------------------=
# FUNC: recode
# DESC: Separate input coverage from context enrichment via ordinary lexical substitutions.
# ------------------=
def recode(q):
    name,v=parse(q)
    stem,opts=q.split(' A) ')
    if name=='conditional':
        return q
    if name=='schedule':
        a,b,c,d=v
        stem=f'Process {a} before {b} and {c} after {d}. {b} is last. {d} comes after {a}. Which time sequence works?'
        for s in separate(q)[1]:
            opts=opts.replace(s,' '.join(s))
    elif name=='analogy':
        stem=stem.replace('Tank','Node').replace('feeds','sends water to').replace('corresponds to','matches')
    elif name=='spatial':
        stem=f'A point is at ({v[0]},{v[1]}). Mirror across the x axis then turn left one quarter circle around zero. Where is it?'
    elif name=='algebra':
        stem=stem.replace('twice x','two times x').replace('twice','two times').replace('What remains','What is the result')
    else:
        stem=f'Lamp {v[0]} is off at first. Switch once for each change between two next bits in {v[1]}. What state after the last bit?'
    return stem+' A) '+opts
