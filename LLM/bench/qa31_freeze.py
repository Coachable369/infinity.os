"""Seal unseen arithmetic inputs. Equation annotations are confined to the scoring process."""
import ast
from collections import Counter
from fractions import Fraction
import random
from qa30_freeze import arithmetic,DATA,PINS
from qa30_eval import COMMITMENT,folder,read,output,save,require,digest
from evidence_reader import numbers,programs
from ard_reason import separate

OPS={ast.Add:'+',ast.Sub:'-',ast.Mult:'*',ast.Div:'/'}


# ------------------------=
# FUNC: combine
# DESC: Normalize commutative operands only and check exact rational results.
# ------------------=
def combine(op,a,b):
    x,y=a[0],b[0]
    if op in '+*' and a[1]>b[1]:
        a,b=b,a
    v=x+y if op=='+' else x-y if op=='-' else x*y if op=='*' else x/y
    return v,'('+a[1]+op+b[1]+')'


# ------------------------=
# FUNC: leaf
# DESC: Preserve the numerical identity of an explicit quantity.
# ------------------=
def leaf(v):
    return Fraction(v),str(Fraction(v))


# ------------------------=
# FUNC: parse
# DESC: Read the restricted public arithmetic annotation without executing expressions.
# ------------------=
def parse(node):
    if isinstance(node,ast.Constant) and type(node.value) in (float,int):
        return leaf(str(node.value))
    if isinstance(node,ast.BinOp) and type(node.op) in OPS:
        return combine(OPS[type(node.op)],parse(node.left),parse(node.right))
    raise ValueError('unsupported annotation')


# ------------------------=
# FUNC: shape
# DESC: Reconstruct the operand direction used by the frozen enumeration.
# ------------------=
def shape(values,steps):
    op,i,j=steps[0]
    result=leaf(values[i])
    for sign,k in [(op,j),*steps[1:]]:
        rhs=leaf(values[k])
        if sign in '-/' and rhs[0]>result[0]:
            result,rhs=rhs,result
        result=combine(sign,result,rhs)
    return result


# ------------------------=
# FUNC: references
# DESC: Index original annotations offline and bar ambiguous duplicate keys.
# ------------------=
def references():
    require(digest(DATA/'SVAMP.json')==PINS['SVAMP.json'])
    refs={}
    for r in read(DATA/'SVAMP.json'):
        key=' '.join((r['Body']+' '+r['Question']).split()).lower()
        if key in refs and refs[key]!=r['Equation']:
            refs[key]=None
        else:
            refs[key]=r['Equation']
    return refs


# ------------------------=
# FUNC: audit
# DESC: Separate number matches, structural matches and ambiguous operand identities.
# ------------------=
def audit(form):
    refs=references()
    counts=Counter()
    for (line,_),(task,g,i,side) in zip(read(form/'inputs.json'),read(form/'keys.json'),strict=True):
        if task!='math' or side:
            continue
        text,opts=separate(line)
        target=int(opts[0])
        counts['n']+=1
        values=numbers(text)
        if not values:
            counts['inadmissible']+=1
            continue
        gold=parse(ast.parse(refs[text.lower()],mode='eval').body)
        require(gold[0]==target)
        matches=[shape(values,s) for v,s,_ in programs(text,values) if v==target]
        require(all(v==target for v,s in matches))
        counts['numeric']+=bool(matches)
        counts['multiple_formulas']+=len(set(matches))>1
        counts['structural']+=gold in matches
        counts['unique_sources_and_structural']+=gold in matches and len(values)==len(set(values))
        counts['numeric_only']+=bool(matches) and gold not in matches
    return dict(counts)


# ------------------------=
# FUNC: freeze
# DESC: Hold out whole masked bodies and keep both answer orders for every new problem.
# ------------------=
def freeze(out):
    prior=folder(85572)
    require(digest(prior/'lock.json')==COMMITMENT)
    for k,pin in read(prior/'lock.json').items():
        require(digest(prior/(k+'.json'))==pin)
    for name in ('gsm-train.jsonl','SVAMP.json'):
        require(digest(DATA/name)==PINS[name])
    old=audit(prior)
    print(old)
    save(out,'audit',old)
    seen={g for tag,g,i,side in read(prior/'keys.json') if tag=='math'}
    rng=random.Random(310066)
    rows=[]
    for g,s,a,b in arithmetic(rng):
        if g in seen:
            continue
        seen.add(g)
        i=len(rows)//2
        for side,(x,y) in enumerate([(a,b),(b,a)]):
            rows.append(([f'{s} A) {x} B) {y} Answer A or B.',0],['math',g,i,side]))
        if len(rows)==256:
            break
    require(len(rows)==256 and len({r[0] for r,k in rows})==256)
    rng.shuffle(rows)
    save(out,'inputs',[r for r,k in rows])
    save(out,'keys',[k for r,k in rows])
    save(out,'lock',{k:digest(out/(k+'.json')) for k in ['inputs','keys']})
    print(digest(out/'lock.json'))


if __name__=='__main__':
    freeze(output())
