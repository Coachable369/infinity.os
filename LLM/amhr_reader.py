"""Optional CPU reader. Solve a stem first, then reconcile it with a read-only parent choice."""
from time import perf_counter_ns
from aca_reader import Arbitration
from amhr_monitor import admit,risks,CUES
from amhr_graph import compile_plan,bind,render
from amhr_refine import refine,context,initial
from amhr_memory import Routing
from ard_reason import separate
from acf.engine import Goal
from acf.graph import Budget
from cag import Frame
import re

class Reflection(Arbitration):
    # ------------------------=
    # FUNC: __init__
    # DESC: Pin one read-only policy and memory revision to this reader.
    # ------------------=
    def __init__(self,parent,pair,store=None,*,strategy='adaptive',domain='language',**kw):
        super().__init__(parent,pair,store,domain=domain,**kw)
        self.routing=Routing(store if strategy!='no_memory' else None,domain)
        self.strategy=strategy
        self.pending={}

    # ------------------------=
    # FUNC: review_order
    # DESC: Invoke one bounded native review of competing endpoints without sending any answers.
    # ------------------=
    def review_order(self,plan,trace,reviews=None):
        nodes=sorted({x for a,k,b in plan.facts for x in (a,b)})
        if len(nodes)<2:
            return
        ids={x:'entity'+str(i) for i,x in enumerate(nodes)}
        relations=tuple((ids[a],k,ids[b]) for a,k,b in plan.facts)
        frame=Frame(ids[nodes[0]],relations=relations,confidence=1.)
        goal=Goal('Determine '+plan.kind+' '+plan.goal[0]+' from constraints',tuple(ids.values()),
                  'analogy','relations',examples=tuple((a,b) for a,k,b in relations[:8]))
        key=(goal.intent,goal.options,relations)
        if reviews is not None and key in reviews:
            trace.update(advisory=reviews[key],review_reused=True)
        else:
            r=self.parent.base.activate(goal,frame=frame,budget=Budget(steps=3,experts=2,activations=24))
            trace.update(advisory=r.index,specialists=r.stats['specialists'],bridges=r.stats['bridges_used'],
                         cycles=r.stats['cycles'],review_reused=False)
            if reviews is not None and len(reviews)<128:
                reviews[key]=r.index
        choice=trace['advisory']
        if choice is not None and plan.goal[0] in ('min','max') and nodes[choice]!=trace['result']:
            trace['issues'].append('expert_disagreement')

    # ------------------------=
    # FUNC: derive
    # DESC: Keep all candidate construction, retry decisions and proofs blind to options and parent margins.
    # ------------------=
    def derive(self,stem,reviews=None):
        start=perf_counter_ns()
        admission=admit(stem,self.words)
        plan=compile_plan(stem) if admission.active else None
        if not plan:
            return None,None,dict(reason='unbound' if admission.active else admission.issues[0],
                                  unknown=len(admission.symbols),ns=perf_counter_ns()-start)
        key=context(plan,initial(plan))
        credit=self.routing.credit(key)
        finding,t=refine(plan,self.routing.estimate,self.strategy,credit)
        t.update(symbols=admission.symbols,spans=admission.spans,unknown=len(admission.symbols),
                 specialists=[],cycles=0,bridges=[],reason='proved' if t['verified'] else finding.gap)
        if plan.op=='order' and t['verified'] and t['reconsidered'] and self.strategy not in ('rule','detection'):
            self.review_order(plan,t,reviews)
        t.update(ns=perf_counter_ns()-start)
        return plan,finding,t

    # ------------------------=
    # FUNC: batch
    # DESC: Map proved results to exactly one choice and expose each change relative to ACA.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384 or any(type(q)!=str or len(q)>8192 for q in prompts):
            raise ValueError('batch quota')
        if self.routing.index:
            self.routing.index.check()
        plans={}
        reviews={}
        for i,q in enumerate(prompts):
            cut=q.find(' A) ')
            if cut<0 or '?' not in q[:cut]:
                continue
            # All supported plans require a premise separator and exactly one query.
            stem=q[:cut]
            if ('.' not in stem and ';' not in stem) or stem.count('?')!=1:
                continue
            stem,options=separate(q)
            if len(options)==2:
                plans[i]=(*self.derive(stem,reviews),options)
        answers=super().batch(prompts)
        for i,t in enumerate(self.traces):
            if i not in plans:
                t['amhr']=dict(reason='parent_contract',issues=risks(t) if t['called'] else [])
                continue
            plan,finding,a,opts=plans[i]
            t['amhr']=a
            a['parent']=answers[i]
            a['parent_risks']=risks(t)
            if not plan:
                continue
            a['parent_route']=t['route']
            a['parent_reason']=t['reason']
            t['ns']+=a['ns']
            t['specialists']=[*t['specialists'],*a['specialists']]
            t['bridges']=[*t['bridges'],*a['bridges']]
            t['cycles']+=a['cycles']
            t['called']=True
            vote=bind(plan,finding,opts)
            a['mapped']=vote
            if vote:
                if answers[i]*vote<=0:
                    answers[i]=float(vote)
                t.update(reason='independent_proof',route='answer')
            elif finding.gap=='deferred':
                t.update(reason='budget_retained',route='retained')
            else:
                answers[i]=0.
                t.update(reason=finding.gap or 'no_unique_match',route='clarify')
            a['changed']=a['parent']!=answers[i]
            t.update(changed=t['prior']!=answers[i],candidate=vote,final=answers[i])
        return answers

    # ------------------------=
    # FUNC: respond
    # DESC: Keep one bounded ephemeral fact buffer per topic and require explicit unambiguous continuation.
    # ------------------=
    def respond(self,text):
        if self.routing.index:
            self.routing.index.check()
        if not isinstance(text,str) or len(text)>8192 or text.startswith('/'):
            if text=='/reset':
                self.pending.clear()
            return super().respond(text)
        key=self.session.active
        combined=text
        if '?' in text:
            prior=self.pending.get(key,'')
            if prior and re.fullmatch(r'(?i)(who|which|what|where|is it)\b[^.?]*\?',text):
                combined=prior+' '+text
            plan,f,a=self.derive(combined)
            if plan:
                result=dict(called=True,amhr=a,reason=a['reason'],specialists=a['specialists'],
                            bridges=a['bridges'],cycles=a['cycles'])
                if not a['verified']:
                    return dict(result,route='clarify',reply='Which constraint is missing or should take precedence?')
                words=render(plan,f)
                return dict(result,route='answer',value=f.value,reply='. '.join(words)+'.')
        response=super().respond(text)
        response['amhr']=dict(reason='inherited_dialogue',issues=risks(response))
        if text.endswith('.') and text.isascii() and len(text)<=512 and CUES.search(text):
            previous=self.pending.get(key,'')
            joined=(previous+' '+text).strip()
            if len(joined)>1536 or len(self.pending)>=8 and key not in self.pending or joined.count('.')>12:
                self.pending.pop(key,None)
                return dict(route='clarify',reason='topic_budget',called=True,reply='Please restate the constraints together.')
            self.pending[key]=joined
        elif '?' not in text:
            self.pending.pop(key,None)
        return response

    # ------------------------=
    # FUNC: inspection
    # DESC: Include evidence and reversal decisions without exposing private memory contents.
    # ------------------=
    def inspection(self,t):
        a=t.get('amhr',{})
        if not a.get('op'):
            return super().inspection(t) if 'route' in t and 'reason' in t else str(t.get('choice'))
        return (f"{a['op']} · {a['steps']} proposals · {a['disposition']} · {a['reason']}"+
                f" | issues {a['issues']} | confidence {a['confidence_before']:.3f} → {a['confidence_after']}"+
                f" | alternatives {a['hypotheses']} | evidence {a['proof']}")
