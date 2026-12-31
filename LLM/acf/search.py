"""Iterative bounded associative traversal. A branch never revisits its own ancestors."""
from dataclasses import dataclass
from .graph import Budget,Meter,node,TOKEN
from .native import concepts

@dataclass
class Step:
    path: tuple
    signal: float
    state: object
    origin: str
    verified: bool = True
    usefulness: float = 0.
    decision: str = 'advance'

# ------------------------=
# FUNC: activate
# DESC: Beam expansion preserves branch state, merges duplicates and lets expert outputs propose new routes.
# ------------------=
def activate(native,graphs,text,domain='any',budget=Budget(),evaluate=None,bridges=None,mode='full',seeds=(),meter=None):
    if not TOKEN.fullmatch(domain) or len(graphs)>3 or len(seeds)>16:
        raise ValueError('invalid request')
    meter = meter or Meter(budget)
    words = concepts(text)
    starts = list(dict.fromkeys([node(s) for s in seeds]+['c:'+w for w in words]))
    state = native.encode(text,meter) if native and mode!='static' else None
    if state is not None:
        starts.insert(0,'s:'+str(native.route(state)))
    beam = [Step((s,),1.,state,'input') for s in starts[:32] if meter.allow(1024)]
    seen = set()
    trace = []
    stale = 0
    while beam and meter.cycles<budget.steps and meter.allow():
        meter.cycles += 1
        proposals = {}
        gain = 0.
        for step in beam:
            if not meter.allow():
                break
            key = step.path[-1]
            if key in seen:
                meter.repeats += 1
                continue
            seen.add(key)
            trace.append(step)
            meter.activations += 1
            meter.depth = max(meter.depth,len(step.path)-1)
            if evaluate:
                gain = max(gain,evaluate(step,meter))
                if meter.stop:
                    break
                if step.decision=='abandon':
                    continue
            x = step.state
            candidates = []
            if key.startswith('s:') and native and x is not None and mode!='static':
                y = native.apply(int(key[2:]),x,meter)
                if y is not None:
                    step.state = x = y
                    if mode!='fixed' and len(meter.specialists)<budget.experts:
                        nxt = native.route(y,meter.specialists)
                        candidates.append(('s:'+str(nxt),.72,'residual'))
                    if bridges and meter.bridges<budget.bridges and meter.allow(1024):
                        candidates.extend(bridges(y,meter))
            for graph in graphs:
                for edge in graph.links(key,domain)[:budget.width]:
                    if edge.losses>edge.wins or (edge.domain not in ('any',domain) and edge.origin!='source'):
                        meter.inhibited += 1
                        continue
                    # Only explicit bindings or supplied relations may constitute recall evidence.
                    origin = edge.origin if key.startswith('m:') or edge.origin in ('given','source') else 'association'
                    candidates.append((edge.dst,edge.score(domain),origin))
            for dst,score,origin in candidates:
                if dst in step.path or dst in seen:
                    meter.repeats += 1
                    continue
                verified = step.verified and origin in ('verified','external','correction','import','given')
                strength = step.signal*(.94 if verified else .88*score)
                if strength<.012+.015*max(0,step.usefulness):
                    meter.inhibited += 1
                    continue
                if dst in proposals and proposals[dst].signal>=strength:
                    meter.repeats += 1
                    continue
                if dst not in proposals and not meter.allow(512):
                    break
                proposals[dst] = Step(step.path+(dst,),strength,x,origin,verified)
        stale = 0 if gain>0 else stale+1
        # A fresh supplied link can complete an analogy even when the prefix was hypothetical.
        # Visiting that link cannot upgrade the prefix into verified evidence.
        if evaluate and stale>=3 and not any(s.verified or s.origin in ('residual','given') for s in proposals.values()):
            meter.stop = meter.stop or 'plateau'
        beam = sorted(proposals.values(),key=lambda s:(-s.signal,s.path))[:budget.width]
    meter.stop = meter.stop or ('depth' if beam else 'exhausted')
    return trace,meter
