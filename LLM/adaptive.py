"""Optional CPU decision layer. No authority to publish or to issue its own learning attestations."""
import argparse
from dataclasses import dataclass
import json
import sys
import time

from acf.graph import Budget,Meter
from acf.tasks import parse_task
from dam_route import Index,activated
from dam_learning import observation
from dam_causal import Causal,calibration,evidence,cues,CHANNELS
from fabric_action_reader import ActionReader
from pathways import Problem,OPS,step,foundation


@dataclass(frozen=True)
class Decision:
    value: object
    path: tuple
    stats: dict
    trace: tuple


# ------------------------=
# FUNC: solve
# DESC: Compare bounded sequences against demonstrations. Score routes without inspecting query answers.
# ------------------=
def solve(task,index=None,prior=None,budget=Budget(activations=256,width=5)):
    meter = Meter(budget)
    if not isinstance(task,Problem):
        raise ValueError('typed problem required')
    q = index.query(task.domain,task.cues,budget.activations) if index else None
    initial = tuple(x for x,y in task.examples)
    target = tuple(y for x,y in task.examples)
    beam = [(0.,(),initial,task.query)]
    seen = set()
    trace = []
    winner = None
    cap = min(task.depth,budget.steps)
    while beam and meter.cycles<cap and meter.allow():
        meter.cycles += 1
        proposals = {}
        for credit,path,state,value in beam:
            prev = path[-1] if path else 'start'
            bias = q.biases('p:'+prev) if q else {}
            proposals_for_state = []
            for op in OPS:
                if not meter.allow(256+32*len(state)*len(value)):
                    break
                meter.activations += 1
                learned = prior.weight(task.cues,prev,op) if prior else 0.
                recalled = bias.get('p:'+op,0.)
                new = tuple(step(op,row) for row in state)
                answer = step(op,value)
                if (new,answer) in seen:
                    meter.repeats += 1
                    continue
                trial = path+(op,)
                reward = credit*.75+learned+recalled
                fit = sum(a==b for x,y in zip(new,target) for a,b in zip(x,y))/(len(state)*len(value))
                proposals_for_state.append((reward+fit,trial,new,answer))
            if meter.stop:
                break
            for candidate in proposals_for_state:
                priority,trial,new,answer = candidate
                key = new,answer
                if key not in proposals or proposals[key][0]<priority:
                    proposals[key] = candidate
        if meter.stop:
            break
        ordered = sorted(proposals.values(),key=lambda r:(-r[0],r[1]))
        exact = [r for r in ordered if r[2]==target]
        beam = ordered[:budget.width]
        seen.update((r[2],r[3]) for r in beam)
        meter.depth = meter.cycles
        trace.extend((meter.depth,r[1],r[0],r[2]==target) for r in beam)
        if exact:
            if len({r[3] for r in exact})==1:
                winner = exact[0]
                meter.stop = 'consistent'
            else:
                meter.stop = 'ambiguous'
            break
    if q:
        index.check()
    meter.stop = meter.stop or 'exhausted'
    stats = meter.report()
    if stats['wall_ms']>budget.wall_ms or stats['cpu_ms']>budget.cpu_ms:
        winner = None
        stats['stop'] = 'deadline'
    stats['memories'] = q.trace if q else []
    return Decision(winner[3] if winner else None,winner[1] if winner else (),stats,tuple(trace))


# ------------------------=
# FUNC: proposed
# DESC: Capture executed transitions as unsigned proposals. Only the external verifier may approve them.
# ------------------=
def proposed(task,path,success,reference,kind='procedural'):
    if not 1<=len(path)<=task.depth or any(op not in OPS for op in path):
        raise ValueError('bad route')
    events = []
    for i,(a,b) in enumerate(zip(('start',)+path,path)):
        if a!=b:
            events.append(observation('p:'+a,'p:'+b,task.domain,kind,task.cues,success,
                                      reference+'x'+str(i),len(path)/4))
    return events


class Adaptive(ActionReader):
    # ------------------------=
    # FUNC: __init__
    # DESC: Restore verified ACF assets and load optional adapters without touching default operation.
    # ------------------=
    def __init__(self,store=None,cpp=True):
        self.index = Index(store) if store else None
        self.prior = foundation() if cpp else None
        self.causal = calibration() if cpp else None
        self.last = None
        super().__init__()

    # ------------------------=
    # FUNC: reason
    # DESC: Search for compositional solutions with one consistent profile generation.
    # ------------------=
    def reason(self,task,budget=Budget(activations=256,width=5)):
        self.last = solve(task,self.index,self.prior,budget)
        return self.last

    # ------------------------=
    # FUNC: activate
    # DESC: Extend real ACF junctions where authorized while retaining explicit evidence precedence.
    # ------------------=
    def activate(self,goal,context=None,budget=Budget()):
        if self.index:
            return activated(self.fabric,goal,self.index,context,budget=budget)
        return self.fabric.decide(goal,context=context,budget=budget)

    # ------------------------=
    # FUNC: batch
    # DESC: Intercept only supported comparisons. Keep chat, geometry, recall and explicit graph semantics.
    # ------------------=
    def batch(self,prompts):
        self.last = None
        out = [0.]*len(prompts)
        rest = []
        for i,text in enumerate(prompts):
            if '\n' in text or '\r' in text:
                raise ValueError('one prompt per record')
            try:
                goal,_ = parse_task(text)
            except ValueError:
                goal = None
            if goal and goal.output in ('cause','effect') and (self.index or self.causal):
                v = evidence(self,goal)
                margin,trace = Causal.rank(goal,v,self.causal,self.index)
                self.last = dict(channels=dict(zip(CHANNELS,map(float,v))),memories=trace,
                                 domain=goal.output,context=cues(goal,v))
                if abs(margin)>1e-8:
                    self.requests += 1
                    out[i] = margin
                    continue
            rest.append(i)
        if rest:
            for i,v in zip(rest,super().batch([prompts[i] for i in rest]),strict=True):
                out[i] = v
        return out

    # ------------------------=
    # FUNC: close
    # DESC: Drop all request state. The host owns sign-out and revocation of the underlying store.
    # ------------------=
    def close(self):
        self.index = self.last = None
        super().close()


# ------------------------=
# FUNC: inspect
# DESC: Display request-local branches or signed channel evidence with no keys or raw user memories.
# ------------------=
def inspect(result):
    lines = []
    if isinstance(result,Decision):
        for depth,path,score,valid in result.trace:
            lines.append(f"{depth:2}  {'◆' if valid else '·'}  {' → '.join(path):38} {score:+.3f}")
        stats = result.stats
    else:
        stats = result or {}
        for channel,v in stats.get('channels',{}).items():
            lines.append(f'{channel:20} {v:+.3f}')
    for m in stats.get('memories',[]):
        lines.append(f"  ↳ {m['at']} → {m['to']}   {m['credit']:+.3f}   n={m['visits']}   {m['kind']}")
    return '\n'.join(lines)


# ------------------------=
# FUNC: main
# DESC: Accept a prompt or bounded JSON problem. The diagnostic process has no personal storage grant.
# ------------------=
def main():
    p = argparse.ArgumentParser()
    p.add_argument('input')
    p.add_argument('--inspect',action='store_true')
    p.add_argument('--problem',action='store_true')
    args = p.parse_args()
    if len(args.input)>8192:
        p.error('input quota')
    engine = Adaptive()
    try:
        if args.problem:
            d = json.loads(args.input)
            task = Problem(d['domain'],tuple(d['cues']),tuple((tuple(x),tuple(y)) for x,y in d['examples']),
                           tuple(d['query']),d.get('depth',3))
            result = engine.reason(task,Budget(activations=256,width=5))
            data = dict(value=result.value,path=result.path,cycles=result.stats['cycles'],stop=result.stats['stop'])
        else:
            pred = engine.batch([args.input])[0]
            data = dict(choice=None if not pred else int(pred<0))
        if args.inspect:
            print(inspect(engine.last),file=sys.stderr)
        print(json.dumps(data))
    finally:
        engine.close()

if __name__=='__main__':
    main()
