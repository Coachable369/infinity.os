"""Hypotheses are independent of choice text. Only proof can authorize an answer."""
from dataclasses import replace
from amhr_graph import compute,Finding,render
from ard import Scene,Edge
from ard_structure import paths
from math import isfinite
import hashlib

# ------------------------=
# FUNC: initial
# DESC: Produce a cheap local candidate, retaining unsupported ambiguity instead of guessing a winner.
# ------------------=
def initial(plan):
    if plan.op=='order':
        if plan.goal[0]=='test':
            _,a,b=plan.goal
            direct=(a,plan.kind,b) in plan.facts
            inverse=(b,plan.kind,a) in plan.facts
            if direct!=inverse:
                return Finding(direct,plan.facts)
        else:
            vertices={v for x,k,y in plan.facts for v in (x,y)}
            unavailable={e[0 if plan.goal[0]=='max' else 2] for e in plan.facts}
            heads=tuple(sorted(vertices-unavailable))
            if plan.goal[0]!='order' and len(heads)==1:
                return Finding(heads[0],plan.facts)
            return Finding(None,plan.facts,heads,'partial')
    if plan.op=='mapping':
        nodes={x for edge in plan.facts for x in edge}
        q=plan.goal[0]
        degree=lambda x:tuple(sum(e[i]==x for e in plan.facts) for i in (0,1))
        peers=tuple(sorted(v for v in nodes-{q} if degree(v)==degree(q)))
        return Finding(peers[0] if len(peers)==1 else None,plan.facts,peers,'' if len(peers)==1 else 'ambiguous')
    if plan.op=='implication':
        rules,obs=plan.facts
        positive={b for a,b in rules if any(k==a and truth for _,k,truth in obs)}
        if plan.goal[0]=='test' and plan.goal[2] in positive:
            return Finding(not plan.goal[3],rules)
        return Finding(None,rules,gap='indirect')
    if plan.op=='affine':
        a,b,n=plan.facts
        return Finding(a*plan.goal[0]+b,(a,b),gap='partial' if n>1 else '')
    if plan.op=='plane':
        result=compute(replace(plan,facts=plan.facts[:1]))
        return replace(result,gap='partial' if len(plan.facts)>1 else '')
    if plan.op=='transition':
        state,equal,bits=plan.facts
        # A change-only stream telescopes to endpoint parity. Equal pairs also depend on length.
        if not equal:
            state=state^(bits[0]!=bits[-1])
            return Finding(state==plan.goal[0].endswith(' on') if plan.goal[0].startswith('is it')
                           else ('on' if state else 'off'),(bits[0],bits[-1]))
    return Finding(None,(),gap='indirect')

# ------------------------=
# FUNC: counterfactual
# DESC: Perturb an assumption in a private branch. Never treat a perturbation as evidence.
# ------------------=
def counterfactual(plan):
    if plan.op=='implication':
        rules,obs=plan.facts
        return replace(plan,facts=(rules,tuple((x,k,not truth) for x,k,truth in obs)))
    if plan.op=='order':
        a,k,b=plan.facts[0]
        return replace(plan,facts=((b,k,a),*plan.facts[1:]))
    if plan.op=='mapping':
        a,b=plan.facts[0]
        return replace(plan,facts=((b,a),*plan.facts[1:]))
    if plan.op=='plane':
        return replace(plan,facts=tuple(reversed(plan.facts)))
    if plan.op=='transition':
        return replace(plan,facts=(not plan.facts[0],*plan.facts[1:]))
    a,b,n=plan.facts
    return replace(plan,facts=(a,b,n+1 if n<20 else n-1))

# ------------------------=
# FUNC: verify
# DESC: Cross-check proof obligations independently of the native prior or an answer key.
# ------------------=
def verify(plan,result):
    if result.gap or result.value is None:
        return False
    if plan.op=='order':
        edges=plan.facts
        if plan.goal[0]=='order':
            p=result.value
            return all(p.index(a)<p.index(b) for a,_,b in edges)
        if plan.goal[0]=='test':
            _,a,b=plan.goal
            if not result.value:
                a,b=b,a
            links=paths(Scene(edges=[Edge(*e) for e in edges]),extra_ordered=(plan.kind,))[0]
            return (a,plan.kind,b) in links and (b,plan.kind,a) not in links
        return not any(e[2 if plan.goal[0]=='min' else 0]==result.value for e in edges)
    if plan.op=='transition':
        state,equal,bits=plan.facts
        parity=(bits[0]!=bits[-1]) ^ (equal and (len(bits)-1)%2==1)
        outcome='on' if state^parity else 'off'
        expected=plan.goal[0].endswith(' '+outcome) if plan.goal[0].startswith('is it') else outcome
        return result.value==expected
    return bool(result.evidence)

# ------------------------=
# FUNC: context
# DESC: Describe a reusable decision point without names, values, prompt text or answer options.
# ------------------=
def context(plan,first):
    return (plan.op,first.gap or 'local','compound' if len(plan.facts)>1 else 'single',
            'missing' if first.value is None else 'candidate')

# ------------------------=
# FUNC: refine
# DESC: Reopen an incomplete premise within a strict three-branch budget and preserve the last valid result.
# ------------------=
def refine(plan,policy,mode='adaptive',credit=0.):
    if mode not in ('adaptive','random','rule','forced','fixed','detection','confidence','no_memory'):
        raise ValueError('mode')
    first=initial(plan)
    key=context(plan,first)
    pre,utility,post=policy(key)
    if not all(isfinite(v) and 0<=v<=1 for v in (pre,utility,post)) or not -1<=credit<=1:
        raise ValueError('invalid reliability')
    flags=[first.gap] if first.gap else []
    if pre<.65:
        flags.append('uncertain')
    if mode=='no_memory':
        credit=0.
    investigate=bool(flags or utility+.3*credit>.35)
    if mode=='random':
        investigate=hashlib.sha256(repr(plan).encode()).digest()[0]<128
    elif mode=='rule':
        investigate=bool(first.gap)
    elif mode=='confidence':
        investigate=pre<.8
    elif mode in ('fixed','forced'):
        investigate=True
    elif mode=='detection':
        investigate=False
    # Shared procedural credit may prune discretionary work, never a missing proof.
    elif not first.gap and credit<-.5 and utility+.5*credit<.55:
        investigate=False
    trace=dict(context=key,initial=first.value,initial_gap=first.gap,issues=flags,
         confidence_before=pre,expected_benefit=utility,credit=credit,reconsidered=investigate,
         hypotheses=[dict(strategy='local',value=first.value,gap=first.gap,alternatives=first.alternatives)],
         backtracked=False,verified=False,op=plan.op,goal=plan.goal,premises=plan.facts)
    if not investigate and first.gap:
        final=Finding(None,(),gap='deferred')
    else:
        # Full consistency is mandatory even for a cheap proposal. A disagreement cannot authorize guessing.
        proof=compute(plan)
        if investigate:
            trace['hypotheses'].append(dict(strategy='composition',value=proof.value,gap=proof.gap,
                                             alternatives=proof.alternatives))
            trace['backtracked']=first.value!=proof.value or bool(first.gap)
            if mode=='forced' or mode not in ('fixed','rule') and (post<.85 or proof.gap or credit>.25):
                alt=counterfactual(plan)
                if alt!=plan:
                    cf=compute(alt)
                    trace['hypotheses'].append(dict(strategy='counterfactual',value=cf.value,gap=cf.gap,
                           changed=cf.value!=proof.value,admissible=False))
        final=proof if investigate or proof.value==first.value else Finding(None,(),gap='inconsistent')
        if final.gap:
            flags.append(final.gap)
        trace['verified']=verify(plan,final)
    if not trace['verified'] and final.value is not None:
        final=Finding(None,(),gap='unproved')
    trace.update(steps=len(trace['hypotheses']),result=final.value,proof=final.evidence,
                 confidence_after=post if trace['verified'] else None,gap=final.gap,
                 disposition='accept' if trace['verified'] else 'clarify')
    return final,trace
