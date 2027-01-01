"""Opt-in continuation. Keep the prior reader intact and compare typed proofs before changing a verdict."""
from dataclasses import asdict
from time import perf_counter_ns
import re
from amhr_reader import Reflection
from amhr_binding import QUERY,NAME,Verifier,prove
from amhr_units import normalize
from ard_reason import separate

class Reconsider(Reflection):
    # ------------------------=
    # FUNC: __init__
    # DESC: Limit alternative generation to authenticated, bounded CPU readers.
    # ------------------=
    def __init__(self,*args,interpreter='learned',**kw):
        super().__init__(*args,**kw)
        if interpreter not in ('learned','fixed','literal','overlap'):
            raise ValueError('unsupported reader')
        self.projection=Verifier()
        self.interpreter=interpreter
        self.statements={}

    # ------------------------=
    # FUNC: derive
    # DESC: Retry a failed parse once with normalized typed units, never with options.
    # ------------------=
    def derive(self,stem,reviews=None):
        original=super().derive(stem,reviews)
        # Reuse the input-only admission record. Check identity before mapping to choices.
        trace=original[2]
        if original[0] and trace['unknown']>1:
            if not all(stem[a:b]==trace['symbols'][i] for a,b,i in trace['spans']):
                raise ValueError('lost identity binding')
            trace['issues'].append('identity_collision_risk')
            trace['requires_identity_check']=True
        if original[0] or original[2]['reason'] not in ('unbound','other_task'):
            return original
        revised=normalize(stem)
        if revised!=stem:
            p,f,t=super().derive(revised,reviews)
            if p:
                t.update(reparsed=True,first_failure=original[2]['reason'],ns=t['ns']+original[2]['ns'])
                t['issues'].append('unbound_initial_parse')
                return p,f,t
        return original

    # ------------------------=
    # FUNC: assess
    # DESC: Recover a typed, answer-blind relationship claim or explicitly defer.
    # ------------------=
    def assess(self,stem):
        if len(stem)>1536 or not stem.endswith('?') or not QUERY.fullmatch(re.split(r'[.;]\s+',stem[:-1])[-1]):
            return None
        return prove(stem,self.projection,self.lang,self.interpreter)

    # ------------------------=
    # FUNC: batch
    # DESC: Run the existing solver unchanged, review eligible evidence claims and expose transitions.
    # ------------------=
    def batch(self,prompts):
        if len(prompts)>16384 or any(type(q)!=str or len(q)>8192 for q in prompts):
            raise ValueError('batch quota')
        if self.routing.index:
            self.routing.index.check()
        candidates={}
        for i,q in enumerate(prompts):
            if '?' not in q or ' A) ' not in q or ' that ' not in q.lower():
                continue
            stem,opts=separate(q)
            if not opts:
                continue
            t=perf_counter_ns()
            claim=self.assess(stem)
            candidates[i]=(claim,opts,perf_counter_ns()-t)
        values=super().batch(prompts)
        for i,t in enumerate(self.traces):
            prior=values[i]
            trace=t['amhr']
            audit=dict(prior=prior,trigger='unanswered' if not prior else 'committed',reason='outside_scope')
            t['revision']=audit
            if i in candidates:
                item,opts,ns=candidates[i]
                t['ns']+=ns
                audit.update(reason='insufficient_evidence',ns=ns)
                if item and not trace.get('verified'):
                    audit.update(claim=asdict(item),reason='claim_verified')
                    label='yes' if item.decision else 'no'
                    choices=[s.rstrip('.') for s in opts]
                    if sorted(choices)!=['no','yes']:
                        audit.update(reason='unsupported_choices')
                        values[i]=0.
                        t.update(route='clarify',reason='no_unique_match',called=True,candidate=0,
                                 changed=bool(t['prior']),final=0.)
                    else:
                        vote=1 if choices[0]==label else -1
                        audit['vote']=vote
                        if prior*vote<=0:
                            values[i]=float(vote)
                            audit.update(reason='corrected_direction' if prior else 'resolved_gap')
                        t.update(route='answer',reason='bound_evidence',called=True,candidate=vote,
                                 changed=t['prior']!=values[i],final=values[i])
            # A missing prediction, or direct conflict with an independently derived result,
            # is observable at verification time. Keep earlier pre-proof alarms separate.
            audit['changed']=prior!=values[i]
            audit['unresolved']=not bool(values[i])
            audit['conflict']=bool(prior*values[i]<0)
            audit['parent_unverified']=not bool(trace.get('parent',prior)) or bool(trace.get('parent',prior)*values[i]<0)
        if self.routing.index:
            self.routing.index.check()
        return values

    # ------------------------=
    # FUNC: respond
    # DESC: Share proof semantics with conversation without ingesting model output as evidence.
    # ------------------=
    def respond(self,text):
        if self.routing.index:
            self.routing.index.check()
        if not isinstance(text,str) or text.startswith('/') or len(text)>1536:
            if text=='/reset':
                self.statements.clear()
            elif isinstance(text,str) and not text.startswith('/'):
                self.statements.pop(self.session.active,None)
            return super().respond(text)
        key=self.session.active
        if text.endswith('?'):
            prefix=self.statements.get(key,'') if QUERY.fullmatch(text[:-1]) else ''
            claim=self.assess((prefix+' '+text).strip())
            if claim:
                return dict(called=True,reason='bound_evidence',route='answer',value=claim.decision,
                            revision=asdict(claim),reply='Yes.' if claim.decision else 'No evidence for that direction.')
            if prefix:
                return dict(called=True,reason='unsupported_direction',route='clarify',
                            reply='Which relationship and direction should I use?')
        elif self.memory:
            if len(text)<=512 and re.fullmatch(rf'{NAME} [a-z ]{{1,144}} {NAME}\.',text):
                state=(self.statements.get(key,'')+' '+text).strip()
                if len(state)>1536 or state.count('.')>8 or key not in self.statements and len(self.statements)>=8:
                    self.statements.pop(key,None)
                    self.pending.pop(key,None)
                    return dict(called=True,reason='topic_budget',route='clarify',
                                reply='Please restate the constraints together.')
                self.statements[key]=state
            else:
                self.statements.pop(key,None)
        return super().respond(text)

    # ------------------------=
    # FUNC: inspection
    # DESC: Report evidence separately from any native or prior choice score.
    # ------------------=
    def inspection(self,t):
        if audit:=t.get('revision'):
            if 'claim' in audit or 'support' in audit:
                return str(audit)
        return super().inspection(t)
