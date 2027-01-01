"""Opt-in runtime arbitration, using existing native review and explicit conversation scopes."""
import re,time
from aca_graph import Branches,SOURCES,equivalent,choose,separate
from aca_policy import Policy
from aca_memory import Expertise
from ali_reader import Runtime,ROOT
from ard_reason import Verdict

FIT=ROOT/'runs/20270101T113357266867Z-58410/policy.json'
PIN='304260d81aa6bbff587fd76aed5933be5c6cca1b841e1bc8f6b374dc1c6e1d22'

class Arbitration(Runtime):
    # ------------------------=
    # FUNC: __init__
    # DESC: Isolate all graphs, feedback and transient state per reader.
    # ------------------=
    def __init__(self,parent,pair,store=None,*,domain='language',mode='ACA'):
        super().__init__(parent,pair,store,domain=domain)
        if mode not in (*SOURCES,'ACA','no_memory','no_bridge','random','confidence','rules'):
            raise ValueError('unknown intervention')
        self.mode=mode
        self.bridges=mode!='no_bridge'
        self.pool=Branches(self.lang,pair,store,domain)
        self.policy=Policy(FIT,PIN)
        self.expertise=Expertise(store,domain) if store and mode!='no_memory' else None
        self.audit={}

    # ------------------------=
    # FUNC: examine
    # DESC: Allocate a second opinion and escalate complex or unresolved cases before native review.
    # ------------------=
    def examine(self,text,state=None):
        self.invoked+=1
        stem,opts=separate(text)
        # Reuse the first two proposals for early agreement on simple prompts.
        budget=5 if state or len(stem.split())>14 or self.mode in SOURCES else 3
        pool=self.pool.candidates(text,state,budget)
        credit=self.expertise if self.mode in ('ACA','no_bridge') else None
        index,scores,reason=self.policy.rank(pool,self.mode,credit)
        selected=pool[index if index is not None else 0]
        conflict=any(not equivalent(c,pool[0]) for c in pool[1:])
        for i,(c,t) in enumerate(zip(pool,scores)):
            t.update(c.audit())
            if t['accepted']:
                t['reason']='selected' if index==i else 'alternative'
        self.audit=dict(arbitration=reason,disagreement=conflict,budget=budget,branches=scores,
              selected=selected.source if index is not None else None,
              graph_changed=index is not None and not equivalent(selected,pool[0]),
              first_vote=choose(stem,opts,pool[0].result) if pool[0].viable else 0,
              lookup_count=sum(c.lookups for c in pool),hits=sum(c.hits for c in pool))
        self.lang.evidence=selected.evidence
        d,v=selected.discourse,selected.result
        if index is None:
            if not d.scene.gaps:
                d.scene.gaps.append(v.request or 'Which subject and direction should I use?')
            return d,Verdict(request=d.scene.gaps[0]),0
        v.stats.update(experience=self.audit['hits'])
        return self.finish(stem,opts,d,v)

    # ------------------------=
    # FUNC: decide
    # DESC: Distinguish invocation, graph substitution, native review and an actual answer change.
    # ------------------=
    def decide(self,text,prior=0.,ongoing=False):
        self.audit={}
        d,v,t=super().decide(text,prior,ongoing)
        t.update(self.audit)
        if self.audit:
            t.update(lookups=self.audit['lookup_count'],retrieved=self.audit['hits'],
                     changed_from_first=t['final']!=float(prior or self.audit['first_vote']))
        t['changed']=t['prior']!=t['final']
        return d,v,t

    # ------------------------=
    # FUNC: batch
    # DESC: Route answerable forms before expensive encoding, with no cross-request semantic cache.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384 or any(not isinstance(q,str) or len(q)>8192 for q in prompts):
            raise ValueError('batch quota')
        if self.lang.lex.index:
            self.lang.lex.index.check()
        priors=self.parent.batch(prompts)
        traces=[]
        for q,y in zip(prompts,priors,strict=True):
            start=time.perf_counter_ns()
            stem,opts=separate(q)
            binary=any(s in ('yes','no') for s in opts)
            numeric=any(re.fullmatch(r'-?[0-9]+(?:\.[0-9]+)?',s) for s in opts)
            reason=None
            if not opts:
                reason='no_choice_contract'
            elif not (numeric or binary):
                reason='unsupported_answer_type'
            elif y:
                reason='committed_parent'
            if reason:
                traces.append(dict(called=False,route='bypass',reason=reason,prior=float(y),final=float(y),
                    candidate=0,changed=False,lookups=0,retrieved=0,unknown=0,lexical=0,cycles=0,
                    specialists=[],bridges=[],ns=time.perf_counter_ns()-start))
            else:
                traces.append(self.decide(q,y)[2])
        if self.lang.lex.index:
            self.lang.lex.index.check()
        self.traces=traces
        return [t['final'] for t in traces]

    # ------------------------=
    # FUNC: inspection
    # DESC: Display evidence quality and the winning binding without printing private memory terms.
    # ------------------=
    @staticmethod
    def inspection(t):
        rows=[f"{t['route']}  {t['reason']}  |  {t.get('arbitration','no graph comparison')}"]
        for b in t.get('branches',[]):
            mark='◆' if b['reason']=='selected' else '·'
            q=b['query']
            edge='unbound'
            if q:
                edge=f"{q['source']} → {'¬' if q['negative'] else ''}{q['kind']} → {q['target']}"
            rows.append(f"{mark} {b['source']:10}  p={b['probability']:.3f}  memory={b['credit']:+.3f}  "
                        f"proof={len(b['proof'])}  {b['reason']:17}  {edge}")
        rows.append(f"Specialists {t.get('specialists',[])}  |  cycles {t.get('cycles',0)}")
        return '\n'.join(rows)
