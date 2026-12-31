"""Bounded optional composition operators for typed requests. No access to prompts or durable grants."""
from dataclasses import dataclass
from itertools import combinations
from acf.graph import Budget,Meter,TOKEN,Graph,Edge
from acf.engine import Goal

@dataclass(frozen=True)
class Plan:
    proposals: tuple
    verified: tuple
    stats: dict

# ------------------------=
# FUNC: construct
# DESC: Propose alternative combinations from independently reached capabilities, then check coverage and conflicts.
# ------------------=
def construct(fabric,needs,resources,conflicts=(),limit=3,budget=Budget()):
    if not 1<=len(needs)<=6 or not 1<=len(resources)<=32 or not 1<=limit<=4 or len(conflicts)>32:
        raise ValueError('combination quota')
    if any(len(values)>8 for values in resources.values()) or any(len(pair)!=2 for pair in conflicts):
        raise ValueError('invalid constraint')
    identifiers = [*needs,*resources,*(x for values in resources.values() for x in values)]
    if (not all(TOKEN.fullmatch(x) and x.isalnum() for x in identifiers)
            or any(not set(pair)<=resources.keys() for pair in conflicts) or set(needs)&resources.keys()):
        raise ValueError('unknown or ambiguous resource')
    links = Graph(256)
    for name,traits in resources.items():
        for trait in set(traits):
            links.add(Edge('c:'+trait,'c:'+name,'plan','given'))
    meter = Meter(budget)
    result = fabric.decide(Goal(' '.join(needs),(),'explore','plan'),context=links,budget=budget)
    stats = result.stats
    meter.native_ns = stats['native_ns']
    meter.reserved = stats['reserved']
    meter.activations = stats['activations']
    found = list(dict.fromkeys(step.path[-1][2:] for step in result.trace
                               if len(step.path)>1 and step.path[-1][2:] in resources))
    proposed,accepted = [],[]
    for size in range(1,limit+1):
        for group in combinations(found,size):
            if not meter.allow(512):
                break
            meter.activations += 1
            proposed.append(group)
            if set(needs)<=set().union(*(resources[x] for x in group)) and not any(set(pair)<=set(group) for pair in conflicts):
                accepted.append(group)
        if accepted or meter.stop:
            break
    return Plan(tuple(proposed),tuple(accepted),dict(search=stats,verification=meter.report()))

# ------------------------=
# FUNC: transfer
# DESC: Transfer only independently supported relations demonstrated across domains, never memory assertions.
# ------------------=
def transfer(profile,target,sources,analogues):
    if not TOKEN.fullmatch(target) or not 2<=len(set(sources))<=4 or target in sources or len(analogues)>32:
        raise ValueError('invalid context')
    if not all(TOKEN.fullmatch(k) and TOKEN.fullmatch(v) for k,v in analogues.items()):
        raise ValueError('invalid mapping')
    if len(set(analogues.values()))!=len(analogues):
        raise ValueError('ambiguous mapping')
    _,state = profile.snapshot()
    allowed = {(r['domain'],r['subject'],r['target']) for r in state['records']
               if r['origin']=='verified' and r['success'] and r['kind'] in ('procedure','semantic','success')
               and 'shared_by' not in r}
    observations = {}
    for row in state['edges']:
        a,b = row['src'][2:],row['dst'][2:]
        domain = row['domain']
        if (domain not in sources or (domain,a,b) not in allowed or row['losses'] or
                not row['src'].startswith('c:') or not row['dst'].startswith('c:') or
                a not in analogues or b not in analogues):
            continue
        observations.setdefault((a,b),set()).add(domain)
    graph = Graph(128)
    for (a,b),observed in observations.items():
        if len(observed)>=2:
            graph.add(Edge('c:'+analogues[a],'c:'+analogues[b],target,'model',.8,.65,domains=tuple(sorted(observed))))
    return graph
