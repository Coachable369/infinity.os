"""Stage 3 host experiment. Recover unbound utterances without changing model tokens or prior decisions."""
from dataclasses import asdict
from time import perf_counter_ns
import re
from amhr_prose import Reconsider
from ard_reason import separate
from semantic_roles import Roles,Scope
from semantic_scene import Result,relations,split
from semantic_conditions import implication
from semantic_state import quantities,rules,events
from semantic_composition import combine,arrays,classifications

# ------------------------=
# FUNC: answer
# DESC: Render a typed result independently of candidate answers.
# ------------------=
def answer(value):
    if type(value) is bool:
        return 'yes' if value else 'no'
    return str(value)

# ------------------------=
# FUNC: solve
# DESC: Require a complete interpretable world and a unique projection of its query.
# ------------------=
def solve(stem,model,lex=None,literal=False):
    parts=split(stem)
    if not parts:
        return None,()
    declarations={m[1].lower() for part in parts[:-1] if (m:=re.match(r'^(\w+) (?:means|denotes|stands for) ',part,re.I))}
    spellings={}
    for w in re.findall('[A-Za-z][A-Za-z0-9_]*',stem):
        if w.lower() in declarations or w.lower() in ('is','the','a','an','if','what','who','which','does','it','when','where','every','how','each','all','then','in','he','she','they','this','can','only','are','do','has','no','and','was','will','here'):
            continue
        if spellings.setdefault(w.lower(),w)!=w:
            return Result(None,'identity',issue='case_collision'),()
    facts=parts[:-1]
    numeric=any(re.search(r'\d',s) for s in facts)
    attempts=[]
    if numeric:
        attempts.extend((quantities,arrays,combine))
    attempts.extend((events,implication,rules,relations,classifications))
    solutions=[]
    gaps=[]
    for operation in attempts:
        scope=Scope(model,lex,literal)
        if operation in (quantities,relations):
            result=operation(parts,scope)
        else:
            result=operation(parts)
        if not result:
            continue
        if result.issue:
            if result.issue=='contradiction':
                return result,()
            gaps.append(result)
        else:
            solutions.append((result,tuple(scope.evidence)))
    if not solutions:
        return (gaps[0] if gaps else None),()
    if len({answer(r.value) for r,_ in solutions})>1:
        return Result(None,'interpretation',issue='conflict'),()
    return solutions[0]

class SemanticReader(Reconsider):
    # ------------------------=
    # FUNC: __init__
    # DESC: Share the pinned M7 reader, authorized vocabulary and native lifecycle.
    # ------------------=
    def __init__(self,*args,literal_roles=False,**kw):
        super().__init__(*args,**kw)
        self.roles=Roles()
        self.literal_roles=literal_roles
        self.contexts={}

    # ------------------------=
    # FUNC: interpret
    # DESC: Enforce profile revision validity even for a solved standalone question.
    # ------------------=
    def interpret(self,stem):
        lex=self.lang.lex
        if lex.index:
            lex.index.check()
        result,evidence=solve(stem,self.roles,lex,self.literal_roles)
        if lex.index:
            lex.index.check()
        return result,evidence

    # ------------------------=
    # FUNC: batch
    # DESC: Retain existing decisions and allow exactly one matching option to receive a recovered vote.
    # ------------------=
    def batch(self,prompts):
        values=super().batch(prompts)
        for i,(q,t) in enumerate(zip(prompts,self.traces,strict=True)):
            if values[i]:
                t['semantic']={'reason':'prior_decision'}
                continue
            stem,opts=separate(q)
            if len(opts)!=2 or not opts[0] or not opts[1]:
                t['semantic']={'reason':'unsupported_format'}
                continue
            start=perf_counter_ns()
            lex=self.lang.lex
            calls,hits=lex.calls,lex.hits
            result,evidence=self.interpret(stem)
            t['ns']+=perf_counter_ns()-start
            t['lookups']+=lex.calls-calls
            t['retrieved']+=lex.hits-hits
            trace={'reason':'unbound'}
            t['semantic']=trace
            if not result:
                continue
            trace.update(asdict(result),evidence=evidence,reason=result.issue or 'no_unique_choice')
            if result.issue or result.value is None:
                continue
            expected=answer(result.value)
            choices=[s.strip().rstrip('.') for s in opts]
            if choices.count(expected)!=1:
                continue
            vote=1-2*choices.index(expected)
            values[i]=float(vote)
            trace.update(reason='proved',vote=vote)
            t.update(route='answer',reason='semantic_proof',called=True,final=values[i],candidate=vote,
                     changed=t['prior']!=values[i])
            t['amhr'].update(changed=True,semantic_recovery=True)
        return values

    # ------------------------=
    # FUNC: respond
    # DESC: Keep per-topic observations local and refuse to truncate an over-budget conversation.
    # ------------------=
    def respond(self,text):
        if not isinstance(text,str) or text.startswith('/') or len(text)>8192:
            if text=='/reset':
                self.contexts.clear()
            return super().respond(text)
        if self.routing.index:
            self.routing.index.check()
        original=text
        key=self.session.active
        if text.endswith('?'):
            prior=self.contexts.get(key,'') if self.memory else ''
            if not re.search(r'[.;]\s+',text):
                if prior is None:
                    return dict(called=True,route='clarify',reason='context_budget',reply='Please restate the relevant facts together.')
                if prior:
                    text=prior+' '+text
            else:
                self.contexts.pop(key,None)
            result,evidence=self.interpret(text)
            if result:
                item=dict(called=True,semantic=asdict(result),evidence=evidence)
                if result.issue:
                    return dict(item,route='clarify',reason=result.issue,
                                reply='Which statements should I use?' if result.issue=='contradiction' else 'Which entities or constraints resolve this ambiguity?')
                v=result.value
                label=answer(v)
                if type(v) is str:
                    label=next((x for x in re.findall(r'\w+',text) if x.lower()==v),label)
                return dict(item,route='answer',reason='semantic_proof',value=v,reply=label.capitalize()+'.' if type(v) is bool else label+'.')
        elif self.memory and text.endswith('.'):
            prior=self.contexts.get(key,'')
            joined=(prior+' '+text).strip() if prior is not None else ''
            if not joined or len(joined)>1536 or joined.count('.')>12 or key not in self.contexts and len(self.contexts)>=8:
                if key in self.contexts:
                    self.contexts[key]=None
                return dict(called=True,route='clarify',reason='context_budget',reply='Please restate the relevant facts together.')
            self.contexts[key]=joined
        else:
            self.contexts.pop(key,None)
        return super().respond(original)

    # ------------------------=
    # FUNC: inspection
    # DESC: Identify the winning operation separately from lexical evidence and previous decisions.
    # ------------------=
    def inspection(self,t):
        return str(t['semantic']) if 'semantic' in t else super().inspection(t)

if __name__=='__main__':
    from reader_dispatch import check_workers
    from ali_reader import cli
    import sys
    check_workers()
    cli(sys.argv[1:],SemanticReader)
