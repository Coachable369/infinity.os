"""Capability-scoped local journal. The caller authenticates a principal and keeps signing keys outside model state."""
from contextlib import contextmanager
from copy import deepcopy
from dataclasses import dataclass,asdict
import fcntl
import hashlib
import hmac
import json
import os
from pathlib import Path
import tempfile

from .graph import Graph,Edge,canonical,node,TOKEN,KINDS
from .native import MODEL,concepts

LIMIT = 512
QUOTA = 786432
HISTORY = 4
FORMAT = 'orbit-acf/1'
TRUST = dict(correction=.75,external=.85,verified=.95)
RIGHTS = frozenset(('read','learn','revise','rollback','share','import'))

# ------------------------=
# FUNC: sign
# DESC: Bind authenticated, domain-separated envelopes to the caller's independent capability.
# ------------------=
def sign(key,scope,value):
    if not isinstance(key,bytes) or len(key)<32:
        raise PermissionError('invalid capability')
    return hmac.digest(key,scope.encode()+b'\0'+canonical(value),'sha256').hex()

@dataclass(frozen=True)
class Event:
    kind: str
    subject: str
    target: str
    domain: str
    origin: str
    reference: str
    success: bool = True
    path: tuple = ()
    cost: float = .1

    # ------------------------=
    # FUNC: validate
    # DESC: Limit the evidence language to opaque IDs, finite measures and bounded typed paths.
    # ------------------=
    def validate(self):
        if (self.kind not in KINDS or self.origin not in TRUST or type(self.success)!=bool
                or not all(TOKEN.fullmatch(t) for t in (self.subject,self.target,self.domain,self.reference))
                or self.domain=='any' or self.subject==self.target or len(self.path)>12
                or not 0<=self.cost<=1 or len(set(self.path))!=len(self.path)):
            raise ValueError('invalid experience')
        for item in self.path:
            node(item)
        if self.kind in ('success','failure') and self.success!=(self.kind=='success'):
            raise ValueError('contradictory outcome')
        if self.kind=='fact' and not self.success:
            raise ValueError('negative facts require a replacement')
        if self.path and (self.path[0]!='c:'+self.subject or self.path[-1]!='c:'+self.target):
            raise ValueError('path endpoints')

# ------------------------=
# FUNC: capture
# DESC: Propose a data-only trace after a decision. Only a separate attestor can verify this proposal.
# ------------------=
def capture(answer,kind,origin,reference,success):
    g = answer.anchor.goal
    if answer.index is None or not concepts(g.intent) or not concepts(g.options[answer.index]):
        raise ValueError('no unambiguous decision')
    subject,target = concepts(g.intent)[0],concepts(g.options[answer.index])[0]
    path = next((s.path for s in answer.trace if s.path[0]=='c:'+subject
                 and s.path[-1]=='c:'+target and len(s.path)<=12),())
    return Event(kind,subject,target,g.domain,origin,reference,success,path,
                 min(1.,answer.stats['activations']/answer.stats['cap']['activations']))

# ------------------------=
# FUNC: attest
# DESC: Called by the trusted verifier after independent outcome checking, never by inference.
# ------------------=
def attest(key,user,event):
    event.validate()
    return sign(key,'evidence',dict(user=user,event=asdict(event),bank=MODEL['bank']))

# ------------------------=
# FUNC: empty
# DESC: Initialize an immutable generation with separate records, receipts and learned pathways.
# ------------------=
def empty():
    return dict(edges=[],records=[],receipts=[],tick=0)

# ------------------------=
# FUNC: fact_map
# DESC: Keep unique contextual fact bindings separate from the less trusted association index.
# ------------------=
def fact_map(state):
    return {(r['domain'],r['subject']):r['target'] for r in state['records'] if r['kind']=='fact'}

class Profile:
    # ------------------------=
    # FUNC: __init__
    # DESC: Accept an authenticated host grant. Never infer identity or authorization from prompt data.
    # ------------------=
    def __init__(self,root,user,key,authorities,rights,regression):
        if (not TOKEN.fullmatch(user) or not rights<=RIGHTS or 'read' not in rights
                or not callable(regression) or set(authorities)!=set(TRUST)
                or len(set([key,*authorities.values()]))!=4):
            raise PermissionError('invalid host grant')
        self.user,self.key,self.authorities = user,key,dict(authorities)
        self.rights,self.regression = frozenset(rights),regression
        root = Path(root)
        root.mkdir(mode=0o700,parents=True,exist_ok=True)
        if root.is_symlink() or root.stat().st_uid!=os.getuid() or root.stat().st_mode&0o077:
            raise PermissionError('unsafe storage')
        self.path = root/(hashlib.sha256(user.encode()).hexdigest()+'.json')
        self.scope = FORMAT+'/'+user+'/'+MODEL['bank']
        sign(key,self.scope,{})

    # ------------------------=
    # FUNC: transaction
    # DESC: Serialize journal changes per principal and verify all state before use.
    # ------------------=
    @contextmanager
    def transaction(self,right):
        if right not in self.rights:
            raise PermissionError(right)
        with os.fdopen(os.open(self.path.with_suffix('.lock'),os.O_CREAT|os.O_RDWR|os.O_NOFOLLOW,0o600),'r+b') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX)
            if self.path.is_symlink():
                raise PermissionError('unsafe file')
            if not self.path.exists():
                yield dict(serial=0,history=[empty()])
                return
            with os.fdopen(os.open(self.path,os.O_RDONLY|os.O_NOFOLLOW),'rb') as f:
                raw = f.read(QUOTA+1)
                if len(raw)>QUOTA or os.fstat(f.fileno()).st_mode&0o077:
                    raise ValueError('invalid journal')
            record = json.loads(raw)
            data = record['data']
            if not hmac.compare_digest(record['mac'],sign(self.key,self.scope,data)):
                raise PermissionError('journal integrity')
            yield data

    # ------------------------=
    # FUNC: snapshot
    # DESC: Only return detached values for this principal, never a writable journal handle.
    # ------------------=
    def snapshot(self):
        with self.transaction('read') as data:
            return data['serial'],data['history'][-1]

    # ------------------------=
    # FUNC: graph
    # DESC: Materialize only this domain's authorized, committed pathways.
    # ------------------=
    def graph(self,domain):
        state = self.snapshot()[1]
        return Graph.restore([e for e in state['edges'] if e['domain']==domain],LIMIT)

    # ------------------------=
    # FUNC: commit
    # DESC: Reject destructive changes and failed host regression checks before atomic replacement.
    # ------------------=
    def _commit(self,data,state,replace=(),rollback=False):
        prev = data['history'][-1]
        if len(state['records'])>LIMIT or len(state['receipts'])>LIMIT*2:
            raise OverflowError('profile quota')
        graph = Graph.restore(state['edges'],LIMIT)
        if not rollback:
            facts = fact_map(state)
            for k,v in fact_map(prev).items():
                if k not in replace and facts.get(k)!=v:
                    raise ValueError('retention regression')
            if self.regression(deepcopy(prev),deepcopy(state)) is not True:
                raise ValueError('rejected by regression gate')
        history = data['history'][:-1] if rollback else (data['history']+[state])[-HISTORY:]
        updated = dict(history=history,serial=data['serial']+1)
        raw = canonical(dict(data=updated,mac=sign(self.key,self.scope,updated)))
        if len(raw)>QUOTA:
            raise OverflowError('storage quota')
        tmp = None
        try:
            with tempfile.NamedTemporaryFile(dir=self.path.parent,delete=False) as f:
                tmp = Path(f.name)
                f.write(raw)
                f.flush()
                os.fsync(f.fileno())
            os.replace(tmp,self.path)
            fd = os.open(self.path.parent,os.O_RDONLY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
        finally:
            if tmp:
                tmp.unlink(missing_ok=True)
        return dict(serial=updated['serial'],neural_updates=0,graph_bytes=len(canonical(graph.export())),
                    memory_updates=int(prev['records']!=state['records']),
                    association_updates=int(prev['edges']!=state['edges']))

    # ------------------------=
    # FUNC: learn
    # DESC: Consume a single signed observation, enforcing replay protection and explicit corrections.
    # ------------------=
    def learn(self,event,signature,expected):
        event.validate()
        if not hmac.compare_digest(signature,attest(self.authorities[event.origin],self.user,event)):
            raise PermissionError('unverified observation')
        if event.origin=='correction' and 'revise' not in self.rights:
            raise PermissionError('correction not authorized')
        with self.transaction('learn') as data:
            state = deepcopy(data['history'][-1])
            if data['serial']!=expected or event.reference in state['receipts']:
                raise ValueError('stale or repeated evidence')
            key = (event.domain,event.subject)
            old = fact_map(state).get(key)
            change = event.kind=='fact' and old is not None and old!=event.target
            if change and event.origin!='correction':
                raise ValueError('conflicting fact')
            if event.kind=='fact':
                state['records'] = [r for r in state['records'] if (r['domain'],r['subject'],r['kind'])!=(*key,'fact')]
            state['receipts'].append(event.reference)
            state['records'].append(dict(asdict(event),confidence=TRUST[event.origin]))
            state['tick'] += 1
            self.update(state,event)
            return self._commit(data,state,{key} if change else ())

    # ------------------------=
    # FUNC: update
    # DESC: Consolidate signed contextual outcomes without promoting associations into declarative facts.
    # ------------------=
    def update(self,state,event):
        if event.kind=='episode':
            return
        graph = Graph.restore(state['edges'],LIMIT)
        domain,source,target = event.domain,event.subject,event.target
        if event.kind=='fact':
            src = 'm:'+source
            for dst,key in list(graph.rows.get(src,{})):
                if key==domain and dst.startswith('c:'):
                    del graph.rows[src][dst,key]
                    graph.size -= 1
            graph.add(Edge(src,'c:'+target,domain,event.origin,.95,TRUST[event.origin],
                           wins=1,last=state['tick'],cost=event.cost))
        else:
            path = event.path or ('c:'+source,'c:'+target)
            if any(k.startswith('m:') for k in path):
                raise ValueError('reserved memory binding')
            pairs = list(zip(path,path[1:]))
            if len(path)>2:
                pairs.append((path[0],path[-1]))
            for a,b in pairs:
                self._adjust(graph,a,b,event,state['tick'])
            if event.kind=='procedure' or not event.success:
                for route in path:
                    if route.startswith('s:'):
                        self._adjust(graph,'m:'+source,route,event,state['tick'])
                        break
        state['edges'] = graph.export()
        if state['tick']%16==0:
            self._decay(state)

    # ------------------------=
    # FUNC: _adjust
    # DESC: Update contextual conditional evidence, not the underlying expert's neural weights.
    # ------------------=
    def _adjust(self,graph,a,b,event,tick):
        row = graph.rows.get(a,{})
        key = (b,event.domain)
        if key not in row:
            if not event.success:
                return
            graph.add(Edge(a,b,event.domain,event.origin,.32,TRUST[event.origin],cost=event.cost))
        e = graph.rows[a][key]
        e.visits += 1
        e.last = tick
        e.cost = .75*e.cost+.25*event.cost
        e.confidence = .8*e.confidence+.2*TRUST[event.origin]
        if event.success:
            e.wins += 1
            e.strength += (1-e.strength)*.5*e.confidence*(1-.7*e.cost)
            e.relevance += .25*(1-e.relevance)
        else:
            e.losses += 1
            e.strength *= 1-.7*TRUST[event.origin]
            e.relevance *= .75
        e.domains = tuple(sorted({v.domain for v in graph.rows[a].values()
                                  if v.dst==b and v.wins>v.losses})[:8])

    # ------------------------=
    # FUNC: _decay
    # DESC: Suppress stale or unsuccessful associations. Preserve explicit facts and consistently useful links.
    # ------------------=
    def _decay(self,state):
        keep = []
        for e in state['edges']:
            if not (e['src'].startswith('m:') and e['dst'].startswith('c:')):
                if state['tick']-e['last']>=8 and e['wins']<=1:
                    e['strength'] *= .85
                if e['losses']>e['wins'] and e['strength']<.12:
                    continue
            keep.append(e)
        state['edges'] = keep

    # ------------------------=
    # FUNC: consolidate
    # DESC: Apply decay and pruning in a separate reversible, regression-checked transaction.
    # ------------------=
    def consolidate(self,expected):
        with self.transaction('learn') as data:
            if expected!=data['serial']:
                raise ValueError('stale revision')
            state = deepcopy(data['history'][-1])
            state['tick'] += 1
            self._decay(state)
            return self._commit(data,state)

    # ------------------------=
    # FUNC: export
    # DESC: Sign only explicitly selected successful evidence for a designated recipient.
    # ------------------=
    def export(self,references,recipient,transfer_key):
        if transfer_key in [self.key,*self.authorities.values()] or recipient==self.user:
            raise PermissionError('dedicated transfer grant required')
        if not TOKEN.fullmatch(recipient) or not references or len(references)>32:
            raise ValueError('invalid selection')
        with self.transaction('share') as data:
            records = [r for r in data['history'][-1]['records'] if r['reference'] in references
                       and r['success'] and r['kind']!='episode' and r['origin'] in ('external','verified')
                       and 'shared_by' not in r]
            # A negative outcome invalidates sharing earlier endorsements of that path.
            failed = {(r['domain'],r['subject'],r['target']) for r in data['history'][-1]['records']
                      if not r['success']}
            if any((r['domain'],r['subject'],r['target']) in failed for r in records):
                raise PermissionError('contested transfer')
            if len(records)!=len(set(references)):
                raise PermissionError('not shareable')
            payload = dict(sender=self.user,recipient=recipient,bank=MODEL['bank'],schema=FORMAT,records=records)
            return canonical(dict(data=payload,mac=sign(transfer_key,'share',payload)))

    # ------------------------=
    # FUNC: accept
    # DESC: Verify an allowlisted sender, recipient and model before replaying typed evidence locally.
    # ------------------=
    def accept(self,blob,sender,transfer_key,expected):
        if transfer_key in [self.key,*self.authorities.values()] or sender==self.user:
            raise PermissionError('dedicated transfer grant required')
        if len(blob)>65536 or 'learn' not in self.rights:
            raise PermissionError('import not authorized')
        bundle = json.loads(blob)
        item = bundle['data']
        if (not hmac.compare_digest(bundle['mac'],sign(transfer_key,'share',item)) or
                (item['sender'],item['recipient'],item['bank'],item['schema'])!=
                (sender,self.user,MODEL['bank'],FORMAT) or not 1<=len(item['records'])<=32):
            raise PermissionError('invalid transfer')
        with self.transaction('import') as data:
            if data['serial']!=expected:
                raise ValueError('stale transfer')
            state = deepcopy(data['history'][-1])
            for raw in item['records']:
                clean = dict(raw)
                clean.pop('confidence')
                event = Event(**clean)
                event.validate()
                if not event.success or event.origin not in ('verified','external') or event.kind=='episode':
                    raise ValueError('unverified transfer')
                key = event.domain,event.subject
                if event.reference in state['receipts'] or (event.kind=='fact' and key in fact_map(state)):
                    raise ValueError('conflicting transfer')
                state['receipts'].append(event.reference)
                state['records'].append(dict(clean,shared_by=sender,confidence=TRUST[event.origin]))
                state['tick'] += 1
                self.update(state,event)
            return self._commit(data,state)

    # ------------------------=
    # FUNC: rollback
    # DESC: Restore the preceding snapshot while preserving replay protection and advancing revision.
    # ------------------=
    def rollback(self,expected):
        with self.transaction('rollback') as data:
            if data['serial']!=expected or len(data['history'])<2:
                raise ValueError('no rollback target')
            prior = deepcopy(data['history'][-2])
            prior['receipts'] = list(data['history'][-1]['receipts'])
            data['history'][-2] = prior
            return self._commit(data,prior,rollback=True)
