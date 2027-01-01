"""Experimental, non-executable concept frames. All numeric state is bounded and CPU resident."""
from dataclasses import dataclass
import ast
import hashlib
import math
import re
import numpy as np

IDENT = re.compile('[a-z][a-z0-9_]{0,31}')
DIM = 128


# ------------------------=
# FUNC: checked
# DESC: Validate small identifiers without accepting expressions, markup or code as facts.
# ------------------=
def checked(values):
    if type(values)!=tuple or len(values)>32 or any(type(v)!=str or not IDENT.fullmatch(v) for v in values):
        raise ValueError('invalid symbolic attributes')
    return values


@dataclass(frozen=True)
class Frame:
    entity: str
    properties: tuple = ()
    ancestors: tuple = ()
    relations: tuple = ()
    quantities: tuple = ()
    requires: tuple = ()
    excludes: tuple = ()
    provenance: str = 'input'
    confidence: float = 0.
    law: str = ''
    roles: tuple = ()

    # ------------------------=
    # FUNC: __post_init__
    # DESC: Bound the data-only graph, quantities, confidence and directed edges before use.
    # ------------------=
    def __post_init__(self):
        checked((self.entity,self.provenance))
        for seq in (self.properties,self.ancestors,self.requires,self.excludes,self.roles):
            checked(seq)
        if type(self.confidence) not in (float,int) or not 0<=self.confidence<=1:
            raise ValueError('confidence')
        if type(self.relations)!=tuple or len(self.relations)>32 or type(self.quantities)!=tuple or len(self.quantities)>16:
            raise ValueError('frame quota')
        for triple in self.relations:
            if len(checked(triple))!=3:
                raise ValueError('directed triple required')
        for role,value,unit in self.quantities:
            checked((role,unit))
            if type(value) not in (float,int) or not abs(value)<=1e12:
                raise ValueError('quantity')
        if type(self.law)!=str or len(self.law)>160 or len(set(self.roles))!=len(self.roles) or len(self.roles)>6:
            raise ValueError('formula quota')
        if self.law:
            principle(self.law,self.roles)

    # ------------------------=
    # FUNC: features
    # DESC: Separate evidence metadata from features and preserve order for non-symmetric relationships.
    # ------------------=
    def features(self):
        yield 'name',self.entity
        for key in ('properties','ancestors','requires','excludes'):
            for word in getattr(self,key):
                yield key,word
        for a,r,b in self.relations:
            yield 'relation',r
            yield 'edge',(a,r,b)
        for role,v,unit in self.quantities:
            yield 'unit',(role,unit)
            yield 'value',(role,unit,math.copysign(math.log1p(abs(v)),v))
        if self.law:
            yield 'law',principle(self.law,self.roles)

    # ------------------------=
    # FUNC: encode
    # DESC: Pool role-separated signed features into 128 channels, optionally applying a learned metric.
    # ------------------=
    def encode(self,metric=None):
        vec = np.zeros(DIM,dtype=np.float32)
        planes = {'name':0,'properties':32,'ancestors':64}
        for kind,item in self.features():
            code = hashlib.blake2b(repr((kind,item)).encode(),digest_size=8).digest()
            for c in code:
                vec[c%32+planes.get(kind,96)] += 1 if c<128 else -1
        if metric is not None:
            vec *= np.asarray(metric,dtype=np.float32)
        return vec/max(float(np.linalg.norm(vec)),1e-8)


# ------------------------=
# FUNC: polynomial
# DESC: Perform exact sparse addition or multiplication with explicit work and coefficient bounds.
# ------------------=
def polynomial(a,b,product=False):
    if len(a)*len(b)>1024:
        raise ValueError('polynomial quota')
    out = {} if product else a.copy()
    for k,v in b.items():
        for i,w in (a.items() if product else [((),1)]):
            key = tuple(sorted(i+k))
            out[key] = out.get(key,0)+v*w
            if len(key)>16 or abs(out[key])>10**20 or len(out)>64:
                raise ValueError('coefficient quota')
    return {k:v for k,v in out.items() if v}


# ------------------------=
# FUNC: principle
# DESC: Normalize a restricted arithmetic tree by role with no evaluation of Python source.
# ------------------=
def principle(text,roles):
    if not 0<len(text)<=160 or not re.fullmatch('[a-z0-9_+*/(), .-]+',text):
        raise ValueError('unsupported expression')
    try:
        tree = ast.parse(text.strip(),mode='eval').body
    except (SyntaxError,RecursionError) as e:
        raise ValueError('invalid formula') from e
    if sum(1 for _ in ast.walk(tree))>52:
        raise ValueError('expression quota')
    one = {():1}

    # ------------------------=
    # FUNC: reduce_node
    # DESC: Return rational polynomials, allowing division only by manifestly positive expressions.
    # ------------------=
    def reduce_node(node):
        if isinstance(node,ast.Name) and node.id in roles:
            return {(str(roles.index(node.id)),):1},one
        if isinstance(node,ast.Constant) and type(node.value)==int and abs(node.value)<=10000:
            return ({():node.value} if node.value else {}),one
        if isinstance(node,ast.UnaryOp) and isinstance(node.op,ast.USub):
            a,b = reduce_node(node.operand)
            return {k:-v for k,v in a.items()},b
        if isinstance(node,ast.Call) and isinstance(node.func,ast.Name) and node.func.id in ('min','max') and len(node.args)==2 and not node.keywords:
            children = sorted(pack(*reduce_node(arg)) for arg in node.args)
            key = node.func.id+repr(children)
            if len(key)>1024:
                raise ValueError('nested expression')
            return {(key,):1},one
        if isinstance(node,ast.BinOp):
            a,b = reduce_node(node.left)
            c,d = reduce_node(node.right)
            if isinstance(node.op,ast.Div):
                if not c or min(c.values())<=0 or any(len(term)>2 for k in c for term in k):
                    raise ValueError('unestablished denominator')
                return polynomial(a,d,True),polynomial(b,c,True)
            if isinstance(node.op,ast.Mult):
                return polynomial(a,c,True),polynomial(b,d,True)
            if isinstance(node.op,(ast.Add,ast.Sub)):
                if isinstance(node.op,ast.Sub):
                    c = {k:-v for k,v in c.items()}
                return polynomial(polynomial(a,d,True),polynomial(b,c,True)),polynomial(b,d,True)
        raise ValueError('unknown operand')

    # ------------------------=
    # FUNC: pack
    # DESC: Give algebraically equivalent scalar multiples a deterministic key.
    # ------------------=
    def pack(a,b):
        scale = math.gcd(*a.values(),*b.values())
        return tuple(tuple(sorted((k,v//scale) for k,v in part.items())) for part in (a,b))
    return pack(*reduce_node(tree))


# ------------------------=
# FUNC: same_law
# DESC: Compare normalized expressions by exact cross multiplication over positive real inputs.
# ------------------=
def same_law(left,right):
    if not left.law or not right.law or len(left.roles)!=len(right.roles):
        return False
    a,b = map(dict,principle(left.law,left.roles))
    c,d = map(dict,principle(right.law,right.roles))
    return polynomial(a,d,True)==polynomial(b,c,True)
