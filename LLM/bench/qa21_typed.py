"""Diagnostic upper bounds only. No oracle state or translation code is linked into Ariaes."""
from qa21_text import frozen_rows
from qa21_freeze import *
from qa21_tasks import parse,arcs,order,check
from ard import Scene,Edge
from ard_reason import infer
from pathways import Problem
from itertools import permutations

# ------------------------=
# FUNC: relation
# DESC: Check one proposed directed fact with the existing ARD verifier.
# ------------------=
def relation(edges,x,k,y):
    return infer(Scene(edges=edges,query=Edge(x,k,y))).value

# ------------------------=
# FUNC: ordering
# DESC: Give ARD the explicit order graph and require every comparison to have a unique direction.
# ------------------=
def ordering(v,change):
    a,b,c,d=v
    edges=[Edge(x,'before',y) for x,y in order(v) if not change or (x,y)!=(d,c)]
    if change:
        edges.append(Edge(c,'before',d))
    answers=[]
    for p in permutations(v):
        if all(relation(edges,x,'before',y) is True for x,y in zip(p,p[1:])):
            answers.append(''.join(p))
    return answers[0] if len(answers)==1 else None

# ------------------------=
# FUNC: match
# DESC: Delegate checking of each edge in candidate bijections to ARD, using host enumeration.
# ------------------=
def match(v,change):
    src,dst=v[:4],v[4:]
    if change:
        dst=dst[0],dst[2],dst[1],dst[3]
    expected=arcs(src)
    edges=[Edge(x,'feeds',y,direct=True) for x,y in sorted(arcs(dst))]
    valid=[]
    for p in permutations(dst):
        rename=dict(zip(src,p))
        # Direct edges are required, so inferred transitive flow cannot substitute for adjacency.
        if all(infer(Scene(edges=edges,query=Edge(rename[x],'feeds',rename[y],direct=True))).value is True
               for x,y in sorted(expected)):
            valid.append(rename[src[2]])
    return valid[0] if len(valid)==1 else None

# ------------------------=
# FUNC: coordinate
# DESC: Test CPP generalization from auxiliary off-task points, without using the question output.
# ------------------=
def coordinate(r,v,change):
    samples=[(1,3),(-2,4),(3,0)]
    examples=tuple((x,tuple(-a if change else a for a in x[::-1])) for x in samples)
    result=r.reason(Problem('spatial',('mirror','turn'),examples,tuple(map(int,v)),3))
    return dict(answer=str(result.value) if result.value is not None else None,
                path=result.path,cycles=result.stats['cycles'],stop=result.stats['stop'])

# ------------------------=
# FUNC: calculation
# DESC: Compile observation sequences to checked arithmetic without evaluating them on the host.
# ------------------=
def calculation(g,v,change):
    if g=='algebra':
        n,m=v
        return f'calc\tPython: x={m}; y={n}-2*x; print({n}{"+" if change else "-"}2*y)'
    bits=v[1]
    terms=[f'(({a}+{b})%2)' for a,b in zip(bits,bits[1:])]
    return f'calc\tprint(({int(change)}+{"+".join(terms)})%2)'

# ------------------------=
# FUNC: program
# DESC: Test the frozen transitive entailment head in isolation from the polarity operation.
# ------------------=
def program(g,v,change):
    a,b,c,n=v
    end='outside' if change else c
    return f'{a} implies {b}. {b} implies {c}. Does {a} imply {end}? A) Yes B) No Answer A or B.'

# ------------------------=
# FUNC: derive
# DESC: Separate native, assisted and host-composed interventions and label counterfactual inputs.
# ------------------=
def derive(rows,r,base,change):
    calls=[]
    for i,(_,q,_) in enumerate(rows):
        g,v=parse(q)
        if g=='conditional':
            calls.append((i,program(g,v,change)))
        elif g in ('switch','algebra'):
            calls.append((i,calculation(g,v,change)))
    reply=dict(zip([i for i,_ in calls],native(base,[x for _,x in calls]),strict=True))
    items=[]
    for i,(_,q,_) in enumerate(rows):
        g,v=parse(q)
        other={}
        if g=='conditional':
            status,m=reply[i]
            value=('it is not an '+v[0]+'.') if status==0 and m>0 else None
            other=dict(support=m,status=status,host='contraposition',expect=None if change else check(q))
        elif g=='schedule':
            value=ordering(v,change)
            a,b,c,d=v
            valid=[p for p in permutations(v) if p[-1]==b and p.index(a)<p.index(d)
                   and (p.index(c)<p.index(d))==change]
            require(len(valid)==(2 if change else 1))
            other=dict(host='permutations',expect=None if change else check(q),orders=len(valid))
        elif g=='analogy':
            value=match(v,change)
            other=dict(host='bijection',expect=v[5] if change else check(q))
        elif g=='spatial':
            other=coordinate(r,v,change)
            value=other.pop('answer')
            other.update(expect=str((-int(v[1]),-int(v[0]))) if change else check(q),host='demonstrations')
        else:
            status,m=reply[i]
            value=None
            if status==3:
                value=str(int(m)) if g=='algebra' else ('off','on')[int(m)]
            if g=='algebra':
                expect=str(3*int(v[0])-4*int(v[1])) if change else check(q)
            else:
                expect=('off' if check(q)=='on' else 'on') if change else check(q)
            other=dict(host='compile',status=status,expect=expect)
        hit=value==other['expect']
        if change and g=='conditional':
            hit=status==0 and m<0
        items.append(dict(id=i,answer=value,correct=hit,**other))
    return items

# ------------------------=
# FUNC: experiment
# DESC: Audit standard runtime on the same stems and record component-level interventions separately.
# ------------------=
def experiment(out,base,r,rows):
    t=metrics()
    observed=derive(rows,r,base,False)
    altered=derive(rows,r,base,True)
    require([x['id'] for x in observed]==[x['id'] for x in altered]==list(range(144)))
    require(all(item['expect']==check(q) for item,(_,q,_) in zip(observed,rows)))
    e=metrics()
    save(out,'interventions',dict(original=observed,counterfactual=altered,cpu=e[1]-t[1],elapsed=e[0]-t[0]))
    lines=[q for g,q,y in rows]
    raw=native(base,['calc\t'+separate(q)[0] for q in lines])
    save(out,'open',raw)
    for start in range(0,144,24):
        a,b=observed[start:start+24],altered[start:start+24]
        print(rows[start][0],sum(x['correct'] for x in a),sum(x['correct'] for x in b),
              sum(x['answer']!=y['answer'] for x,y in zip(a,b)),a[0],b[0],flush=True)
    require(frozen_rows()==rows)

if __name__=='__main__':
    out=output()
    rows=frozen_rows()
    with tempfile.TemporaryDirectory(dir=out) as d:
        db=Store(d,'ard',secrets.token_bytes(32),RIGHTS)
        base=instance()
        try:
            experiment(out,base,reader(db,base),rows)
        finally:
            db.close()
            base.close()
