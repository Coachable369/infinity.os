"""Private, revisioned CPU vector profiles shared across Ariaes decision points."""
from dataclasses import dataclass, replace
import hashlib
import hmac
import json
import math
import os
from pathlib import Path
import sqlite3
import stat

import numpy as np

from acf.experience import sign, RIGHTS, TRUST
from acf.graph import canonical, node, TOKEN
from acf.native import MODEL, concepts

FORMAT = 'orbit-dam/1'
PAIR = (MODEL['model'], MODEL['bank'])
KINDS = ('episodic','semantic','procedural','causal','analogical')
LIMIT = 2048
QUOTA = 3145728
DIM = 128
MAX_RECEIPTS = 65536
JOURNAL = b'DAM2'


# ------------------------=
# FUNC: point
# DESC: Validate specialist, bridge, junction and pathway identities without accepting arbitrary instructions.
# ------------------=
def point(key):
    if not isinstance(key,str):
        raise ValueError('invalid junction')
    if key.startswith(('b:','p:')) and TOKEN.fullmatch(key[2:]):
        return key
    return node(key)


# ------------------------=
# FUNC: vector
# DESC: Normalize and pack a bounded local representation as signed bytes.
# ------------------=
def vector(values):
    x = np.asarray(values,dtype=float)
    if x.shape!=(DIM,) or not np.isfinite(x).all() or not 0<np.linalg.norm(x)<1e12:
        raise ValueError('invalid representation')
    return np.rint(x*(127/np.linalg.norm(x))).astype('i1').tobytes().hex()


# ------------------------=
# FUNC: sketch
# DESC: Project normalized concepts and directed adjacent pairs into a stable private-query search space.
# ------------------=
def sketch(terms):
    if not 1<=len(terms)<=32 or any(not TOKEN.fullmatch(t) for t in terms):
        raise ValueError('invalid context')
    x = np.zeros(DIM)
    for seq,weight in ((terms,1.),(zip(terms,terms[1:]),.4)):
        for item in seq:
            codes = hashlib.blake2s(canonical(item),digest_size=8).digest()
            for c in codes:
                x[c%128] += weight if c<128 else -weight
    return vector(x)


# ------------------------=
# FUNC: _checked_sketch
# DESC: Cache only within a single snapshot validation pass, never across profiles.
# ------------------=
def _checked_sketch(terms,checked):
    if checked is None:
        return sketch(terms)
    if terms not in checked:
        checked[terms] = sketch(terms)
    return checked[terms]


@dataclass(frozen=True)
class Memory:
    junction: str
    decision: str
    domain: str
    kind: str
    terms: tuple
    embedding: str
    origin: str
    evidence: str
    wins: int
    losses: int
    confidence: float
    cost: float
    last: int
    contested: bool = False
    source: str = ''

    # ------------------------=
    # FUNC: validate
    # DESC: Reject malformed, oversized, contradictory or unauthenticated storage fields.
    # ------------------=
    def validate(self,checked=None):
        if point(self.junction)==point(self.decision) or self.kind not in KINDS or self.origin not in TRUST:
            raise ValueError('invalid pathway')
        if (not isinstance(self.source,str) or not isinstance(self.terms,tuple) or not 1<=len(self.terms)<=32 or self.domain=='any'
                or any(not isinstance(w,str) or not TOKEN.fullmatch(w)
                       for w in (*self.terms,self.domain,self.evidence,self.source or 'local'))):
            raise ValueError('invalid data identifier')
        if (not isinstance(self.embedding,str) or len(self.embedding)!=DIM*2
                or self.embedding!=_checked_sketch(self.terms,checked)):
            raise ValueError('invalid packed state')
        if (any(type(i)!=int or not 0<=i<2**53 for i in (self.wins,self.losses,self.last))
                or not self.wins+self.losses or type(self.contested)!=bool
                or any(type(v) not in (int,float) or not 0<=v<=1 for v in (self.confidence,self.cost))
                or self.confidence>TRUST[self.origin]):
            raise ValueError('invalid outcome')

    # ------------------------=
    # FUNC: strength
    # DESC: Smooth signed observations independently of query frequency and discount costly paths.
    # ------------------=
    @property
    def strength(self):
        if self.contested:
            return 0.
        return self.confidence*(self.wins-self.losses)/(self.wins+self.losses+2)/(1+self.cost)

    # ------------------------=
    # FUNC: pathway
    # DESC: Identify the same contextual claim regardless of its authority.
    # ------------------=
    @property
    def pathway(self):
        return self.junction,self.decision,self.domain,self.kind,self.terms,self.embedding

    # ------------------------=
    # FUNC: key
    # DESC: Never merge counters from different authorities or imported and local votes.
    # ------------------=
    @property
    def key(self):
        return self.pathway+(self.origin,self.source)


class Store:
    # ------------------------=
    # FUNC: __init__
    # DESC: Bind one authenticated profile to a shared private SQLite file and a host-held independent secret.
    # ------------------=
    def __init__(self,root,user,key,rights=('read',)):
        root = Path(root)
        meta = root.lstat()
        if (not stat.S_ISDIR(meta.st_mode) or meta.st_mode&0o077 or meta.st_uid!=os.getuid()
                or not TOKEN.fullmatch(user) or not set(rights)<=RIGHTS or 'read' not in rights):
            raise PermissionError('private directory and authenticated grant required')
        self.user,self._key,self.rights = user,key,frozenset(rights)
        self.space = sign(key,'namespace',[FORMAT,user])
        # Keep existing authenticated journals and SQLite sidecars together.
        # Never merge two stores or follow a dangling legacy symlink.
        journals = [root/name for name in ('ariaes-memory.sqlite3', 'aries-memory.sqlite3',
                                            'orbit-memory.sqlite3')]
        existing = [p for p in journals if os.path.lexists(p)]
        if len(existing) > 1:
            raise ValueError('conflicting memory journals')
        path = existing[0] if existing else journals[0]
        fd = os.open(path,os.O_RDWR|os.O_CREAT|os.O_NOFOLLOW,0o600)
        info = os.fstat(fd)
        os.close(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_uid!=os.getuid() or info.st_mode&0o077 or info.st_nlink!=1:
            raise PermissionError('unsafe storage')
        db = self.db = sqlite3.connect(path,timeout=2,isolation_level=None)
        db.execute('PRAGMA trusted_schema=OFF')
        db.execute('PRAGMA secure_delete=ON')
        db.execute('PRAGMA max_page_count=32768')
        db.execute('PRAGMA cache_size=-2048')
        db.execute('CREATE TABLE IF NOT EXISTS memory(ns TEXT, rev INTEGER, data BLOB, tag TEXT, PRIMARY KEY(ns,rev)) WITHOUT ROWID')
        db.setlimit(sqlite3.SQLITE_LIMIT_LENGTH,QUOTA+16*MAX_RECEIPTS+4104)

    # ------------------------=
    # FUNC: _tag
    # DESC: Bind version, model pair, identity, sequence number and payload to one authentication tag.
    # ------------------=
    def _tag(self,rev,data):
        return sign(self._key,'profile',[FORMAT,PAIR,self.user,rev,hashlib.sha256(data).hexdigest()])

    # ------------------------=
    # FUNC: snapshot
    # DESC: Return a detached immutable view of the current or a retained revision after integrity checks.
    # ------------------=
    def snapshot(self,rev=None):
        return self._read(rev)[:3]

    # ------------------------=
    # FUNC: _read
    # DESC: Authenticate receipts and active records together. Older snapshots lack replay history.
    # ------------------=
    def _read(self,rev=None):
        if not self.db:
            raise PermissionError('closed profile')
        row = self.db.execute('SELECT rev,data,tag FROM memory WHERE ns=? AND (? IS NULL OR rev=?) ORDER BY rev DESC LIMIT 1',
                              (self.space,rev,rev)).fetchone()
        if row is None:
            if rev is not None:
                raise ValueError('missing revision')
            return 0,0,(),b''
        serial,data,tag = row
        if not hmac.compare_digest(self._tag(serial,data),tag):
            raise ValueError('profile integrity')
        receipts = None
        if data.startswith(JOURNAL):
            count = int.from_bytes(data[4:8],'big')
            if count>MAX_RECEIPTS or len(data)<8+16*count:
                raise ValueError('receipt quota')
            receipts,data = data[8:8+16*count],data[8+16*count:]
        if len(data)>QUOTA:
            raise ValueError('profile quota')
        tick,rows = json.loads(data)
        if len(rows)>LIMIT or type(tick)!=int or not 0<=tick<2**53:
            raise ValueError('quota')
        items = tuple(Memory(**dict(r,terms=tuple(r['terms']))) for r in rows)
        checked = {}
        for m in items:
            m.validate(checked)
        if receipts is None:
            # Legacy aggregates have no proof of origin separation. Permit inspection only.
            items = tuple(replace(m,contested=True) for m in items)
        return serial,tick,items,receipts

    # ------------------------=
    # FUNC: shareable
    # DESC: Do not re-attest legacy aggregates whose individual outcomes cannot be recovered.
    # ------------------=
    def shareable(self):
        _,_,items,receipts = self._read()
        if receipts is None:
            raise PermissionError('legacy journal requires independent verification')
        return items

    # ------------------------=
    # FUNC: _commit
    # DESC: Private writer for trusted learning transactions. Atomically compare versions and retain four states.
    # ------------------=
    def _commit(self,rev,tick,items,grant='learn',events=None):
        if not self.db or grant not in self.rights or grant not in ('learn','rollback','import'):
            raise PermissionError('write not granted')
        if type(tick)!=int or not 0<=tick<2**53 or len(items)>LIMIT or len({m.key for m in items})!=len(items):
            raise ValueError('invalid state')
        checked = {}
        for m in items:
            m.validate(checked)
            if m.last>tick:
                raise ValueError('future observation')
        data = canonical([tick,[vars(m) for m in items]])
        if len(data)>QUOTA:
            raise OverflowError('byte quota')
        db = self.db
        db.execute('BEGIN IMMEDIATE')
        try:
            current,_,_,receipts = self._read()
            if current!=rev:
                raise ValueError('stale writer')
            if receipts is None:
                raise PermissionError('legacy journal requires independent verification')
            # Rollback restores decisions only. Consumption is monotonic across revisions.
            additions = items if events is None else events
            if grant!='rollback' and additions:
                ids = {hmac.digest(self._key,canonical([self.space,m.evidence]),'sha256')[:16]
                       for m in additions}
                if len(ids)!=len(additions):
                    raise ValueError('duplicate evidence')
                if len(receipts)//16+len(ids)>MAX_RECEIPTS:
                    raise OverflowError('evidence quota')
                if any(receipts[i:i+16] in ids for i in range(0,len(receipts),16)):
                    raise ValueError('evidence already consumed')
                receipts += b''.join(sorted(ids))
            data = JOURNAL+(len(receipts)//16).to_bytes(4,'big')+receipts+data
            db.execute('INSERT INTO memory VALUES(?,?,?,?)',(self.space,rev+1,data,self._tag(rev+1,data)))
            db.execute('DELETE FROM memory WHERE ns=? AND rev<=?',(self.space,rev-3))
            db.execute('COMMIT')
        except BaseException:
            db.execute('ROLLBACK')
            raise
        return rev+1

    # ------------------------=
    # FUNC: close
    # DESC: End the capability and release SQLite buffers on sign-out.
    # ------------------=
    def close(self):
        if self.db:
            self.db.close()
        self.db = self._key = None
