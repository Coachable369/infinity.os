"""Conservative adaptive search. Preserve supported decisions and spend only residual budgets."""
from dataclasses import replace
import time
from acf.graph import Budget
from acf.tasks import parse_task
from adaptive import Adaptive, Decision, solve
from dam_causal import Causal, evidence, cues, CHANNELS
from fabric_action_reader import ActionReader

LIMITS = Budget(activations=384,width=5,memory=1048576)


# ------------------------=
# FUNC: recover
# DESC: Retry exhausted search with verified biases, preserving ambiguity and charging both passes.
# ------------------=
def recover(task,index=None,prior=None,budget=LIMITS):
    start,cpu = time.monotonic_ns(),time.process_time_ns()
    first = solve(task,None,None,budget)
    a = first.stats
    if a['stop']!='exhausted' or (index is None and prior is None):
        return first
    remaining = dict(activations=budget.activations-a['activations'],steps=budget.steps-a['cycles'],
                     memory=budget.memory-a['reserved'],cpu_ms=budget.cpu_ms-int(a['cpu_ms'])-1,
                     wall_ms=budget.wall_ms-int(a['wall_ms'])-1)
    if min(remaining.values())<=0:
        return first
    other = solve(task,index,prior,replace(budget,**remaining))
    stats = other.stats.copy()
    for key in ('activations','reserved','cycles','repeats','inhibited'):
        stats[key] += a[key]
    stats.update(retry=True,first_cycles=a['cycles'],cpu_ms=(time.process_time_ns()-cpu)/1e6,
                 wall_ms=(time.monotonic_ns()-start)/1e6)
    trace = first.trace+tuple((d+a['cycles'],*rest) for d,*rest in other.trace)
    if stats['wall_ms']>budget.wall_ms or stats['cpu_ms']>budget.cpu_ms:
        stats['stop'] = 'deadline'
        return Decision(None,(),stats,trace)
    return Decision(other.value,other.path,stats,trace)


class Guarded(Adaptive):
    # ------------------------=
    # FUNC: reason
    # DESC: Preserve the first valid executable program and recover only when no solution was found.
    # ------------------=
    def reason(self,task,budget=LIMITS):
        self.last = recover(task,self.index,self.prior,budget)
        return self.last

    # ------------------------=
    # FUNC: batch
    # DESC: Require both projection and similarity support before filling a causal abstention.
    # ------------------=
    def batch(self,prompts):
        self.last = None
        margins = ActionReader.batch(self,prompts)
        for i,(prompt,margin) in enumerate(zip(prompts,margins,strict=True)):
            if margin or (self.causal is None and self.index is None):
                continue
            try:
                goal,context = parse_task(prompt)
            except ValueError:
                continue
            if context is not None or goal.output not in ('cause','effect') or goal.constraints or goal.forbidden:
                continue
            values = evidence(self,goal)
            vote,trace = Causal.rank(goal,values,self.causal,self.index)
            supported = bool(abs(vote)>1e-8 and vote*values[1]>0 and vote*values[2]>0)
            self.last = dict(channels=dict(zip(CHANNELS,map(float,values))),memories=trace,
                             domain=goal.output,context=cues(goal,values),supported=supported)
            if supported:
                margins[i] = vote
        return margins
