"""Sparse directed pathways. No model weights, prompts, or executable actions in the graph."""
from dataclasses import asdict, dataclass, field
import json
import math
import re
import time

ORIGINS = {'source','correction','external','verified','model','import','given'}
KINDS = {'fact','concept','episode','procedure','semantic','success','failure'}
TOKEN = re.compile('[a-z0-9][a-z0-9_-]{0,39}')
MAX_EDGES = 16384
MAX_ROW = 48

# ------------------------=
# FUNC: canonical
# DESC: Stable portable encoding with no nonfinite values or executable serialization.
# ------------------=
def canonical(value):
    return json.dumps(value,sort_keys=True,separators=(',',':'),allow_nan=False).encode()

# ------------------------=
# FUNC: node
# DESC: Validate typed data identifiers, including the current specialist namespace.
# ------------------=
def node(value,experts=512):
    if not isinstance(value,str) or len(value)>42:
        raise ValueError('bad identifier')
    tag,_,term = value.partition(':')
    if tag not in ('s','c','m','r') or not TOKEN.fullmatch(term):
        raise ValueError('bad node')
    if tag=='s' and (not term.isdigit() or int(term)>=experts or str(int(term))!=term):
        raise ValueError('bad specialist')
    return value

@dataclass(slots=True)
class Edge:
    src: str
    dst: str
    domain: str
    origin: str
    strength: float = .6
    confidence: float = .5
    relevance: float = .7
    cost: float = 1.
    visits: int = 0
    wins: int = 0
    losses: int = 0
    last: int = 0
    domains: tuple = ()

    # ------------------------=
    # FUNC: validate
    # DESC: Reject impossible statistics and unsupported origins before admitting a link.
    # ------------------=
    def validate(self,experts):
        if node(self.src,experts)==node(self.dst,experts) or self.origin not in ORIGINS:
            raise ValueError('invalid arc')
        if len(self.domains)>8 or not all(TOKEN.fullmatch(v) for v in (self.domain,*self.domains)):
            raise ValueError('invalid context')
        for v in (self.strength,self.confidence,self.relevance,self.cost):
            if type(v) not in (int,float) or not math.isfinite(v) or not 0<=v<=1:
                raise ValueError('invalid score')
        for v in (self.visits,self.wins,self.losses,self.last):
            if type(v)!=int or not 0<=v<2**63:
                raise ValueError('invalid count')

    # ------------------------=
    # FUNC: success
    # DESC: Smooth verified outcomes independently of activation count.
    # ------------------=
    @property
    def success(self):
        return (1+self.wins)/(2+self.wins+self.losses)

    # ------------------------=
    # FUNC: score
    # DESC: Downweight distant contexts unless successful transfer has been observed.
    # ------------------=
    def score(self,domain):
        transfer = min(1.,len(set(self.domains))*.2)
        match = 1 if self.domain in (domain,'any') else .28+.55*transfer
        return self.strength*(.5+.5*self.relevance)*(.5+self.confidence*.5)*(.5+self.success*.5)*match/(1+.25*self.cost)

class Graph:
    # ------------------------=
    # FUNC: __init__
    # DESC: Allocate rows lazily. Expansion changes an explicit capacity rather than a dense matrix.
    # ------------------=
    def __init__(self,limit=MAX_EDGES,experts=512):
        if not 1<=limit<=MAX_EDGES or not 1<=experts<=65536:
            raise ValueError('invalid bounds')
        self.rows,self.size,self.limit,self.experts = {},0,limit,experts

    # ------------------------=
    # FUNC: add
    # DESC: Reserve both halves of a bidirectional insertion before changing either row.
    # ------------------=
    def add(self,edge,both=False):
        arcs = [edge]
        if both:
            from dataclasses import replace
            arcs.append(replace(edge,src=edge.dst,dst=edge.src))
        for e in arcs:
            e.validate(self.experts)
            row = self.rows.get(e.src,{})
            if (e.dst,e.domain) in row:
                raise ValueError('duplicate edge')
            if len(row)>=MAX_ROW or self.size+len(arcs)>self.limit:
                raise OverflowError('pathway quota')
        for e in arcs:
            self.rows.setdefault(e.src,{})[e.dst,e.domain] = e
            self.size += 1

    # ------------------------=
    # FUNC: links
    # DESC: Return a bounded, stably ordered fanout with the strongest context per target.
    # ------------------=
    def links(self,src,domain):
        best = {}
        for e in self.rows.get(src,{}).values():
            if e.dst not in best or e.score(domain)>best[e.dst].score(domain):
                best[e.dst] = e
        return sorted(best.values(),key=lambda e:(-e.score(domain),e.dst))

    # ------------------------=
    # FUNC: export
    # DESC: Return a stable sparse snapshot suitable for accounting and regression checks.
    # ------------------=
    def export(self):
        return [asdict(e) for src in sorted(self.rows) for _,e in sorted(self.rows[src].items())]

    # ------------------------=
    # FUNC: restore
    # DESC: Recreate only well-formed sparse state within the caller's quota.
    # ------------------=
    @classmethod
    def restore(cls,items,limit=MAX_EDGES):
        if not isinstance(items,list) or len(items)>limit:
            raise ValueError('oversized graph')
        graph = cls(limit)
        for data in items:
            graph.add(Edge(**{**data,'domains':tuple(data['domains'])}))
        return graph

@dataclass(frozen=True)
class Budget:
    activations: int = 48
    steps: int = 8
    width: int = 6
    experts: int = 4
    bridges: int = 16
    memory: int = 262144
    cpu_ms: int = 100
    wall_ms: int = 250

    # ------------------------=
    # FUNC: __post_init__
    # DESC: Bound every adjustable dimension of exploration.
    # ------------------=
    def __post_init__(self):
        for n,cap in zip(asdict(self).values(),(512,32,32,32,128,4194304,3000,5000),strict=True):
            if type(n)!=int or not 1<=n<=cap:
                raise ValueError('invalid exploration budget')

@dataclass
class Meter:
    cap: Budget
    wall: int = field(default_factory=time.monotonic_ns)
    cpu: int = field(default_factory=time.process_time_ns)
    activations: int = 0
    bridges: int = 0
    cycles: int = 0
    depth: int = 0
    reserved: int = 0
    repeats: int = 0
    inhibited: int = 0
    specialists: list = field(default_factory=list)
    stop: str = ''
    native_ns: int = 0

    # ------------------------=
    # FUNC: allow
    # DESC: Check quotas at each work boundary. Include conservatively charged worker elapsed time.
    # ------------------=
    def allow(self,allocation=0):
        if self.stop:
            return False
        if time.monotonic_ns()-self.wall>=self.cap.wall_ms*1e6:
            self.stop = 'wall'
        elif time.process_time_ns()-self.cpu+self.native_ns>=self.cap.cpu_ms*1e6:
            self.stop = 'cpu'
        elif self.reserved+allocation>self.cap.memory:
            self.stop = 'memory'
        elif self.activations>=self.cap.activations:
            self.stop = 'activations'
        else:
            self.reserved += allocation
        return not self.stop

    # ------------------------=
    # FUNC: report
    # DESC: Separate per-request expenditure from persistent graph and weight changes.
    # ------------------=
    def report(self):
        d = asdict(self)
        d['wall_ms'] = (time.monotonic_ns()-d.pop('wall'))/1e6
        d['cpu_ms'] = (time.process_time_ns()-d.pop('cpu'))/1e6
        d['active_specialists'] = len(set(self.specialists))
        return dict(d,association_updates=0,memory_updates=0,neural_updates=0)
