"""Data-only learning. Only a trusted caller can attest outcomes and run the regression policy."""
from collections import defaultdict
from dataclasses import replace
import hmac
import json

from acf.experience import sign, TRUST
from acf.graph import TOKEN, canonical
from dam import FORMAT, PAIR, Memory, LIMIT, sketch

BATCH = 256
PACKAGE = 131072
EXCHANGE = 'orbit-expertise/2'


# ------------------------=
# FUNC: observation
# DESC: Encode one candidate decision with an external evidence identifier and no implicit authority.
# ------------------=
def observation(junction,decision,domain,kind,terms,success,reference,cost=.1,origin='verified'):
    if type(success)!=bool or origin not in TRUST:
        raise ValueError('invalid outcome')
    m = Memory(junction,decision,domain,kind,tuple(terms),sketch(terms),origin,reference,
               int(success),int(not success),TRUST[origin],cost,0)
    m.validate()
    return m


# ------------------------=
# FUNC: attest
# DESC: Called by the independent verifier. Bind a single-use signed batch to principal, revision and model.
# ------------------=
def attest(key,user,rev,events):
    if not 0<len(events)<=BATCH or len({e.evidence for e in events})!=len(events):
        raise ValueError('invalid evidence batch')
    for m in events:
        m.validate()
        if m.last or m.wins+m.losses!=1 or m.source or m.contested or m.origin!=events[0].origin:
            raise ValueError('raw outcomes required')
    return sign(key,'outcome',[FORMAT,PAIR,user,rev,[vars(e) for e in events]])


# ------------------------=
# FUNC: consolidate
# DESC: Decay old uncertain evidence, protect established skills and limit the total working set.
# ------------------=
def consolidate(state,tick):
    keep = []
    for m in state.values():
        if tick-m.last>1024 and m.wins<3 and m.kind!='semantic':
            if m.losses>m.wins or m.confidence<.25:
                continue
            m = replace(m,confidence=m.confidence*.9)
        keep.append(m)
    keep.sort(key=lambda m:(m.contested or m.kind=='semantic',m.wins>=3,abs(m.strength),m.last),reverse=True)
    if sum(m.contested or m.kind=='semantic' or m.wins>=3 for m in keep)>LIMIT:
        raise OverflowError('protected memory full')
    return {m.key:m for m in keep[:LIMIT]}


# ------------------------=
# FUNC: conflicts
# DESC: Keep lower-trust evidence out of routing and defer imported votes to local verification.
# ------------------=
def conflicts(items):
    local = {m.pathway for m in items if m.origin=='verified' and not m.source}
    blocked = {m.key for m in items if m.origin!='verified' or (m.source and m.pathway in local)}
    groups = defaultdict(set)
    for m in items:
        if m.kind=='semantic' and m.key not in blocked and m.wins>m.losses:
            groups[m.junction,m.domain,m.terms].add(m.decision)
    result = []
    for m in items:
        disputed = m.kind=='semantic' and (len(groups[m.junction,m.domain,m.terms])>1 or m.wins<=m.losses)
        quarantine = m.key in blocked or disputed
        result.append(replace(m,contested=quarantine) if m.contested!=quarantine else m)
    return tuple(result)


class Learner:
    # ------------------------=
    # FUNC: __init__
    # DESC: Require independent proof keys and a mandatory trusted non-regression callback.
    # ------------------=
    def __init__(self,store,keys,guard):
        if not callable(guard) or not keys or not set(keys)<=TRUST.keys() or len(set(keys.values()))!=len(keys):
            raise PermissionError('independent evidence required')
        if store._key in keys.values() or any(not isinstance(v,bytes) or len(v)<32 for v in keys.values()):
            raise PermissionError('separate verifier keys required')
        self.store,self.keys,self.guard = store,dict(keys),guard

    # ------------------------=
    # FUNC: _save
    # DESC: Evaluate proposed state before atomic compare-and-swap. No checkpoint weights are mutable here.
    # ------------------=
    def _save(self,serial,tick,old,new,grant,events):
        if self.guard(old,new) is not True:
            raise ValueError('regression')
        revision = self.store._commit(serial,tick,new,grant,events)
        count = len(events)
        return dict(revision=revision,observations=count,memory_updates=len(set(old)^set(new)),
                    association_updates=count,neural_updates=0,retained=len(new),tick=tick)

    # ------------------------=
    # FUNC: learn
    # DESC: Update only authenticated decisions. Negative experience weakens the specific pathway.
    # ------------------=
    def learn(self,rev,events,proof):
        events = tuple(events)
        if not events or events[0].origin not in self.keys or 'learn' not in self.store.rights:
            raise PermissionError('not authorized')
        expected = attest(self.keys[events[0].origin],self.store.user,rev,events)
        if not hmac.compare_digest(expected,proof):
            raise PermissionError('invalid attestation')
        serial,tick,old = self.store.snapshot()
        if serial!=rev:
            raise ValueError('stale proposal')
        state = {m.key:m for m in old}
        refs = {m.evidence for m in old}
        for m in events:
            if m.evidence in refs:
                raise ValueError('duplicate evidence')
            tick += 1
            past = state.get(m.key)
            if past:
                m = replace(m,wins=past.wins+m.wins,losses=past.losses+m.losses,
                            cost=.8*past.cost+.2*m.cost,source=past.source)
            state[m.key] = replace(m,last=tick)
            if tick%256==0 or len(state)>LIMIT:
                state = consolidate(state,tick)
        return self._save(rev,tick,old,conflicts(tuple(state.values())),'learn',events)

    # ------------------------=
    # FUNC: rollback
    # DESC: Restore retained content as a fresh revision without reusing old attestations.
    # ------------------=
    def rollback(self,rev,prior):
        serial,tick,old = self.store.snapshot()
        if serial!=rev or not 0<prior<rev:
            raise ValueError('invalid rollback')
        return self._save(serial,tick,old,self.store.snapshot(prior)[2],'rollback',())

    # ------------------------=
    # FUNC: export
    # DESC: Limit sharing to explicitly selected non-episodic local successes bound to a recipient.
    # ------------------=
    def export(self,refs,target,revision,key):
        s = self.store
        if ('verified' not in self.keys or 'share' not in s.rights or not TOKEN.fullmatch(target) or target==s.user
                or type(revision)!=int or not 0<=revision<2**53
                or not 0<len(refs)<=64 or key in self.keys.values() or key==s._key):
            raise PermissionError('invalid sharing grant')
        # Only the selected evidence crosses the boundary, never aggregate credit.
        chosen = [replace(m,wins=1,last=0) for m in s.shareable()
                  if m.evidence in refs and not m.source and m.kind!='episodic'
                  and m.origin=='verified' and not m.contested and m.wins and not m.losses]
        if len(chosen)!=len(refs) or {m.evidence for m in chosen}!=set(refs):
            raise PermissionError('unshareable memory')
        data = [EXCHANGE,list(PAIR),s.user,target,revision,[vars(m) for m in chosen]]
        # The transport key alone must never confer outcome authority.
        proof = sign(self.keys['verified'],'verified-expertise',data)
        package = canonical([data,proof,sign(key,'expertise',[data,proof])])
        if len(package)>PACKAGE:
            raise OverflowError('package quota')
        return package

    # ------------------------=
    # FUNC: receive
    # DESC: Trust a designated sender only and reject replays, overwrites, and re-export of imported expertise.
    # ------------------=
    def receive(self,blob,sender,key):
        s = self.store
        if ('verified' not in self.keys or 'import' not in s.rights or type(blob)!=bytes or len(blob)>PACKAGE or key==s._key or key in self.keys.values()
                or sender==s.user or not TOKEN.fullmatch(sender)):
            raise PermissionError('invalid import')
        try:
            data,proof,tag = json.loads(blob)
            if (type(data)!=list or len(data)!=6 or any(type(v)!=str or not v.isascii() for v in (proof,tag))
                    or canonical([data,proof,tag])!=blob):
                raise ValueError('malformed package')
        except (TypeError,RecursionError,OverflowError) as error:
            raise ValueError('malformed package') from error
        rev,tick,old = s.snapshot()
        if (not hmac.compare_digest(sign(key,'expertise',[data,proof]),tag)
                or not hmac.compare_digest(sign(self.keys['verified'],'verified-expertise',data),proof)
                or type(data[4])!=int or data[:-1]!=[EXCHANGE,list(PAIR),sender,s.user,rev]
                or type(data[-1])!=list or not 1<=len(data[-1])<=64):
            raise PermissionError('untrusted or stale package')
        new = list(old)
        occupied = {m.pathway for m in old}
        for row in data[-1]:
            try:
                if type(row)!=dict or type(row.get('terms'))!=list:
                    raise ValueError('malformed record')
                m = Memory(**dict(row,terms=tuple(row['terms'])))
                m.validate()
            except (TypeError,KeyError) as error:
                raise ValueError('malformed record') from error
            if (m.source or m.kind=='episodic' or m.origin!='verified' or m.contested
                    or m.wins!=1 or m.losses or m.last or m.pathway in occupied):
                raise ValueError('untrusted evidence')
            occupied.add(m.pathway)
            tick += 1
            new.append(replace(m,last=tick,source=sender,confidence=min(.75,m.confidence)))
        merged = conflicts(new)
        if any(m.contested for m in merged[len(old):]):
            raise ValueError('conflicting import')
        return self._save(rev,tick,old,merged,'import',new[len(old):])
