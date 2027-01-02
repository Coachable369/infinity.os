"""Small typed networks for relative measurements, reachability and interventions."""
from collections import defaultdict
from fractions import Fraction as Q
import re
from operation_math import WORD
from relation_reader import ordered,paths

W=f'({WORD})'
DIR={'east':(1,0),'west':(-1,0),'north':(0,1),'south':(0,-1)}


# ------------------------=
# FUNC: unique
# DESC: Require one distinct conclusion.
# ------------------=
def unique(items):
    found=set(items)
    if len(found)==1:
        return found.pop()


# ------------------------=
# FUNC: potentials
# DESC: Accumulate offsets or ratios and veto inconsistent constraints even off the query path.
# ------------------=
def potentials(edges,start,scale):
    graph=defaultdict(list)
    for x,y,w in edges:
        graph[x].append((y,w))
        graph[y].append((x,1/w if scale else -w))
    if start not in graph: return {}
    values={}
    for root in [start,*graph]:
        if root in values: continue
        values[root]=(root,Q(int(scale)))
        pending=[root]
        while pending:
            x=pending.pop()
            for y,w in graph[x]:
                value=values[x][1]
                target=(root,value*w if scale else value+w)
                if y in values:
                    if values[y]!=target: return {}
                else:
                    values[y]=target
                    pending.append(y)
    return {x:v for x,(root,v) in values.items() if root==start}


# ------------------------=
# FUNC: measure
# DESC: Resolve arbitrary exchange chains, signed displacements and interval comparisons.
# ------------------=
def measure(facts,q):
    if m:=re.fullmatch(rf'how many {W} (?:for|are equivalent to) (\d+) {W}',q):
        edges=[]
        for line in facts:
            e=re.fullmatch(rf'(one|each|\d+) {W} (?:buys|is worth|equals|converts to) (\d+) {W}',line)
            if not e: return
            edges.append((e[2],e[4],Q(e[3])/int(e[1] if e[1].isdigit() else 1)))
        factor=potentials(edges,m[3],True).get(m[1])
        if factor is not None: return factor*int(m[2])
    if m:=re.fullmatch(rf'(?:what is the )?signed (?:displacement )?(east|west|north|south) (?:offset )?of {W} from {W}',q):
        axes=([],[])
        for line in facts:
            e=re.fullmatch(rf'{W} is (\d+) (east|west|north|south) of {W}',line)
            if not e: return
            for axis,d in zip(axes,DIR[e[3]]):
                axis.append((e[4],e[1],Q(e[2])*d))
        total=0
        for axis,d in zip(axes,DIR[m[1]]):
            offset=potentials(axis,m[3],False).get(m[2])
            if offset is None: return
            total+=d*offset
        return total
    if m:=re.fullmatch(rf'(?:must {W} be|is {W} necessarily) (lighter|heavier)(?: than {W})?',q):
        ranges={}
        for line in facts:
            e=re.fullmatch(rf'{W} weighs (?:(\d+)|between (\d+) and (\d+)) kg',line)
            if not e: return
            lo,hi=int(e[2] or e[3]),int(e[2] or e[4])
            a,b=ranges.get(e[1],(lo,hi))
            if max(lo,a)>min(hi,b): return
            ranges[e[1]]=max(lo,a),min(hi,b)
        left=m[1] or m[2]
        right=m[4] or unique(set(ranges)-{left})
        if left in ranges and right in ranges:
            return ranges[left][1]<ranges[right][0] if m[3]=='lighter' else ranges[left][0]>ranges[right][1]


# ------------------------=
# FUNC: compare
# DESC: Reduce comparisons to typed partial orders and check cycles before inference.
# ------------------=
def compare(facts,q):
    graph=defaultdict(list)
    aliases={}
    axis=None
    for line in facts:
        if m:=re.fullmatch(rf'lesson: {W} means is (above|below|before|after)',line):
            if m[1] in aliases: return
            aliases[m[1]]=m[2]
            continue
        for phrase in line.removesuffix(' in the same race').split(' and '):
            words=phrase.split()
            if len(words)==3 and words[1] in aliases:
                phrase=f'{words[0]} is {aliases[words[1]]} {words[2]}'
            edge=ordered(re.sub(' (finished|happens) ',' happened ',phrase))
            if not edge or axis and edge[0]!=axis: return
            axis,x,y=edge
            graph[x].append((y,len(graph)))
            graph.setdefault(y,[])
    if not graph: return
    closure={x:paths(graph,x) for x in graph}
    loop=any(x in closure[y] for x in graph for y,_ in graph[x])
    if q in ('can both claims hold','are these statements consistent','can all claims hold'):
        return not loop
    if loop: return
    if m:=re.fullmatch(r'is (?:the (\w+) uniquely determined|there a unique (\w+))',q):
        if {'fastest':'speed','tallest':'height','largest':'size','earliest':'time','highest':'vertical'}.get(m[1] or m[2])==axis:
            return any(len(c)==len(graph) for c in closure.values())
    if m:=re.fullmatch(rf'which is (higher|earlier|faster|taller), {W} or {W}',q):
        if {'higher':'vertical','earlier':'time','faster':'speed','taller':'height'}[m[1]]==axis:
            return unique(x for x,y in ((m[2],m[3]),(m[3],m[2])) if y in closure.get(x,{}))


# ------------------------=
# FUNC: relational
# DESC: Join directed relations, retaining argument order and predicate identity.
# ------------------=
def relational(facts,q):
    triples=set()
    for line in facts:
        if line=='no other evidence': continue
        if line.startswith('links run '):
            for pair in line[10:].split(', '):
                m=re.fullmatch(rf'{W} to {W}',pair)
                if not m: return
                triples.add((m[1],'points to',m[2]))
        elif m:=re.fullmatch(rf'{W} (points to|{WORD}s) (?:both )?{W}(?: and {W})?',line):
            for dest in filter(None,(m[3],m[4])):
                triples.add((m[1],m[2],dest))
        else:
            return
    if m:=re.fullmatch(rf'(?:direct destination shared by|which destination do) {W} and {W}(?: share)?',q):
        return unique(z for x,p,z in triples if x==m[1] and p=='points to' and (m[2],p,z) in triples)
    if m:=re.fullmatch(rf'(?:who plays|which has) the same role as {W}',q):
        return unique(b[i] for a in triples for b in triples if a!=b and a[1]==b[1]
                      for i in (0,2) if a[i]==m[1] and b[i]!=m[1])
    if m:=re.fullmatch(rf'complete {W} ?: ?{W} as {W} ?:',q):
        return unique(b[j] for a in triples for b in triples if a[1]==b[1]
                      for i,j in ((0,2),(2,0)) if (a[i],a[j],b[i])==m.groups())
    if m:=re.fullmatch(rf'who wrote the inspiration for {W}',q):
        return unique(x for x,p,y in triples if p=='writes' and (y,'inspires',m[1]) in triples)
    if m:=re.fullmatch(rf'is it established that {W} (raises|lowers|causes) {W}',q):
        if m.groups() in triples: return True
        if 'no other evidence' in facts and len(triples)==2 and any(
                y==m[1] and x not in (y,m[3]) and (x,p,m[3]) in triples for x,p,y in triples):
            return False


# ------------------------=
# FUNC: circuit
# DESC: Propagate deterministic gates with local intervention precedence and no cyclic defaults.
# ------------------=
def circuit(facts,q):
    known,forced,gates={},{},{}
    for line in facts:
        if m:=re.fullmatch(rf'{W} runs if and only if {W} (and|or) {W} are on',line):
            if m[1] in gates: return
            gates[m[1]]=(m[3],m[2],m[4])
        elif m:=re.fullmatch(rf'{W} (?:(?:normally )?copies|alone powers) {W}',line):
            x,y=(m[2],m[1]) if 'alone powers' in line else (m[1],m[2])
            if x in gates: return
            gates[x]=('and',y,y)
        elif m:=re.fullmatch(rf'(?:force|set) {W} (?:to )?(on|off)(?: without changing {W})?',line):
            if m[1] in forced or m[1]==m[3] or m[3] and m[3] not in known: return
            forced[m[1]]=m[2]=='on'
        elif m:=re.fullmatch(rf'disconnect {W}',line):
            if m[1] in forced: return
            forced[m[1]]=False
        else:
            for clause in line.split(' and '):
                m=re.fullmatch(rf'{W} is (on|off)',clause)
                if not m or m[1] in known: return
                known[m[1]]=m[2]=='on'
    if known.keys() & gates.keys(): return
    known.update(forced)
    for _ in range(len(gates)):
        changed=False
        for target,(op,x,y) in gates.items():
            if target not in known and x in known and y in known:
                known[target]=(known[x] and known[y]) if op=='and' else (known[x] or known[y])
                changed=True
        if not changed: break
    if m:=re.fullmatch(rf'(?:is {W} (on|off)|will {W} run)',q):
        x=m[1] or m[3]
        if x in known: return known[x]!=(m[2]=='off')
    if m:=re.fullmatch(rf'which loses power downstream of {W}',q):
        if known.get(m[1]) is False:
            return unique(t for t,(_,x,y) in gates.items() if x==y==m[1] and known.get(t) is False)
