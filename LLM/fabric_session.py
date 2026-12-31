"""Trusted host adapter. A prompt cannot select a principal, issue a grant or supply evidence keys."""
from copy import deepcopy
from acf.engine import Goal
from acf.graph import Budget,Graph,TOKEN
from acf.experience import Profile,capture
from fabric_alignment import align
from fabric_tools import transfer

class Session:
    # ------------------------=
    # FUNC: __init__
    # DESC: Keep authorizations, activation statistics and proposals scoped to one host-authenticated identity.
    # ------------------=
    def __init__(self,fabric,profile):
        if not isinstance(profile,Profile):
            raise PermissionError('authenticated profile required')
        self.fabric,self._profile = fabric,profile
        self._counts = {}
        self._last = None
        self._clock = 0

    # ------------------------=
    # FUNC: ask
    # DESC: Search only authorized bindings, with optional read-only structural transfer. Retain bounded counters.
    # ------------------=
    def ask(self,goal,context=None,*,budget=Budget(),analogy=None):
        self._last = None
        if self._profile is None:
            raise PermissionError('closed session')
        if not isinstance(goal,Goal) or goal.domain=='any':
            raise ValueError('explicit domain required')
        if context is not None:
            if not isinstance(context,Graph) or context.size>64:
                raise ValueError('invalid local input')
            if any(e['origin']!='given' or e['domain']!=goal.domain or
                   not all(e[k].startswith('c:') for k in ('src','dst')) for e in context.export()):
                raise PermissionError('only transient concept links accepted')
        serial,state = self._profile.snapshot()
        graph = Graph.restore([e for e in state['edges'] if e['domain']==goal.domain],640)
        if analogy is not None:
            sources,left,right = analogy
            if not isinstance(sources,tuple) or len(sources)>4 or not all(TOKEN.fullmatch(t) for t in sources):
                raise ValueError('invalid source roles')
            mapped = transfer(self._profile,goal.domain,sources,align(left,right))
            for row in mapped.rows.values():
                for key,e in row.items():
                    if key not in graph.rows.get(e.src,{}):
                        graph.add(e)
        result = self.fabric.decide(goal,context=context,profile=graph,budget=budget)
        if self._profile.snapshot()[0]!=serial:
            raise ValueError('profile changed during inference')
        self._clock += 1
        for step in result.trace:
            if len(step.path)<2:
                continue
            key = (goal.domain,*step.path[-2:])
            if key not in self._counts and len(self._counts)>=512:
                del self._counts[min(self._counts,key=lambda k:self._counts[k][1])]
            prev = self._counts.get(key,(0,0))
            self._counts[key] = (min(2**31-1,prev[0]+1),self._clock)
        result.stats['profile_revision'] = serial
        result.stats['activation_clock'] = self._clock
        if result.index is not None:
            self._last = serial,deepcopy(result)
        return result

    # ------------------------=
    # FUNC: counters
    # DESC: Expose detached, in-session activation counts and last-use ticks without reinforcing the graph.
    # ------------------=
    def counters(self):
        return dict(self._counts)

    # ------------------------=
    # FUNC: propose
    # DESC: Extract a bounded, unsigned strategy proposal. Factual assertions require separate explicit evidence.
    # ------------------=
    def propose(self,kind,origin,reference,success):
        if self._last is None or kind=='fact' or 'learn' not in self._profile.rights:
            raise PermissionError('no permissible learning proposal')
        serial,answer = self._last
        if len(answer.anchor.goal.options[answer.index].split())!=1:
            raise ValueError('ambiguous multiword binding')
        event = capture(answer,kind,origin,reference,success)
        event.validate()
        return serial,event

    # ------------------------=
    # FUNC: confirm
    # DESC: Require the exact current proposal and independent evidence before invoking the transaction gate.
    # ------------------=
    def confirm(self,serial,event,proof):
        if (serial,event)!=self.propose(event.kind,event.origin,event.reference,event.success):
            raise ValueError('changed proposal')
        updated = self._profile.learn(event,proof,serial)
        self._last = None
        return updated

    # ------------------------=
    # FUNC: close
    # DESC: Forget all ephemeral data on sign-out and close this grant without shutting down shared model weights.
    # ------------------=
    def close(self):
        self._last = None
        self._counts.clear()
        self._profile = None
