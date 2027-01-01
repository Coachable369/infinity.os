"""End-to-end evidence boundary checks with ephemeral local identities and no model updates."""
from dataclasses import replace
import json
from pathlib import Path
import secrets
import tempfile
import unittest
from unittest.mock import patch

from acf.graph import canonical
from acf.experience import sign
from dam import Store, RIGHTS, TRUST
from dam_learning import Learner, attest, observation
from dam_route import Index


class Evidence(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Use independent verifier, storage and pair credentials for disposable principals.
    # ------------------=
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent/'runs')
        self.addCleanup(tmp.cleanup)
        self.root = tmp.name
        self.private,self.pair = secrets.token_bytes(32),secrets.token_bytes(32)
        self.keys = {o:secrets.token_bytes(32) for o in ('verified','external','correction')}
        self.a,self.b = self.open('a'),self.open('b')
        self.event = observation('r:compare','s:17','study','causal',('mass',),True,'initial')

    # ------------------------=
    # FUNC: open
    # DESC: Bind a profile to the selected authorization and outcome authorities.
    # ------------------=
    def open(self,user,rights=RIGHTS,keys=None):
        store = Store(self.root,user,self.private,rights)
        self.addCleanup(store.close)
        return Learner(store,keys or self.keys,lambda before,after:True)

    # ------------------------=
    # FUNC: record
    # DESC: Commit one authenticated outcome through the public interface.
    # ------------------=
    def record(self,learner,**values):
        values.setdefault('confidence',TRUST[values.get('origin',self.event.origin)])
        events = [replace(self.event,**values)]
        rev = learner.store.snapshot()[0]
        learner.learn(rev,events,attest(self.keys[events[0].origin],learner.store.user,rev,events))

    # ------------------------=
    # FUNC: test_authorities
    # DESC: Separation holds for either observation order and the effective routing credit is negative.
    # ------------------=
    def test_authorities(self):
        for i,learner in enumerate((self.a,self.b)):
            events = [dict(wins=0,losses=1),dict(origin='external',evidence='other')]
            for v in events[::1-2*i]:
                self.record(learner,**v)
            self.assertLess(Index(learner.store).query('study',('mass',)).biases('r:compare')['s:17'],0)
            for ref in ('initial','other'):
                with self.assertRaises(PermissionError):
                    learner.export([ref],'c',0,self.pair)

    # ------------------------=
    # FUNC: test_unverified
    # DESC: Unverified corrections are retained for inspection but have no independent routing authority.
    # ------------------=
    def test_unverified(self):
        self.record(self.a,origin='correction')
        self.assertFalse(Index(self.a.store).query('study',('mass',)).biases('r:compare'))
        self.assertEqual(self.a.store.snapshot()[2][0].origin,'correction')

    # ------------------------=
    # FUNC: test_loss
    # DESC: No aggregate with a verified failure can be packaged as a win.
    # ------------------=
    def test_loss(self):
        self.record(self.a)
        self.record(self.a,evidence='second')
        self.record(self.a,evidence='failure',wins=0,losses=1)
        with self.assertRaises(PermissionError):
            self.a.export(['failure'],'b',0,self.pair)

    # ------------------------=
    # FUNC: test_transport
    # DESC: A pair key cannot mint evidence, elevate the counters or substitute a verifier.
    # ------------------=
    def test_transport(self):
        self.record(self.a)
        blob = self.a.export(['initial'],'b',0,self.pair)
        data,proof,_ = json.loads(blob)
        stranger = self.open('b',keys={'verified':secrets.token_bytes(32)})
        with self.assertRaises(PermissionError):
            stranger.receive(blob,'a',self.pair)
        with self.assertRaises(PermissionError):
            self.open('b',('read',)).receive(blob,'a',self.pair)
        data[-1][0]['decision'] = 's:25'
        for forged in ([data,sign(self.pair,'expertise',data)],
                       [data,proof,sign(self.pair,'expertise',[data,proof])]):
            with self.assertRaises((PermissionError,ValueError)):
                self.b.receive(canonical(forged),'a',self.pair)
        self.assertEqual(self.b.store.snapshot(),(0,0,()))
        self.b.receive(blob,'a',self.pair)
        self.record(self.b,evidence='local',wins=0,losses=1)
        self.assertLess(Index(self.b.store).query('study',('mass',)).biases('r:compare')['s:17'],0)

    # ------------------------=
    # FUNC: test_bad_batch
    # DESC: Reject malformed evidence even under both signatures without consuming a valid first record.
    # ------------------=
    def test_bad_batch(self):
        self.record(self.a)
        self.record(self.a,evidence='next',decision='s:24')
        blob = self.a.export(['initial','next'],'b',0,self.pair)
        for edit in (dict(evidence='initial'),dict(origin='external'),dict(wins=2),dict(wins=0,losses=1),
                     dict(terms=['changed']),dict(source='c'),dict(contested=True)):
            data = json.loads(blob)[0]
            data[-1][1].update(edit)
            proof = sign(self.keys['verified'],'verified-expertise',data)
            package = canonical([data,proof,sign(self.pair,'expertise',[data,proof])])
            with self.assertRaises(ValueError):
                self.b.receive(package,'a',self.pair)
            self.assertEqual(self.b.store.snapshot(),(0,0,()))
        self.b.receive(blob,'a',self.pair)
        self.assertEqual(len(self.b.store.snapshot()[2]),2)

    # ------------------------=
    # FUNC: test_replay
    # DESC: Rollback and history rotation cannot reset the evidence ledger.
    # ------------------=
    def test_replay(self):
        self.record(self.a)
        self.record(self.a,evidence='rolled')
        self.a.rollback(2,1)
        for i in range(5):
            self.record(self.a,evidence='next'+str(i))
        self.a.store.close()
        reloaded = self.open('a')
        for ref in ('initial','rolled','next0'):
            with self.assertRaises(ValueError):
                self.record(reloaded,evidence=ref)
        self.assertEqual(reloaded.store.snapshot()[0],8)

    # ------------------------=
    # FUNC: test_quota
    # DESC: Full receipt ledgers must reject new events without losing the previous generation.
    # ------------------=
    def test_quota(self):
        with patch('dam.MAX_RECEIPTS',1):
            self.record(self.a)
            before = self.a.store.snapshot()
            with self.assertRaises(OverflowError):
                self.record(self.a,evidence='next')
            self.assertEqual(before,self.a.store.snapshot())

    # ------------------------=
    # FUNC: test_legacy
    # DESC: Allow audit of authenticated v1 records without silently granting them v2 authority.
    # ------------------=
    def test_legacy(self):
        store = self.a.store
        data = canonical([1,[vars(replace(self.event,last=1))]])
        store.db.execute('INSERT INTO memory VALUES(?,?,?,?)',(store.space,1,data,store._tag(1,data)))
        self.assertEqual(store.snapshot()[2][0].evidence,'initial')
        self.assertFalse(Index(store).query('study',('mass',)).biases('r:compare'))
        with self.assertRaises(PermissionError):
            self.a.export(['initial'],'b',0,self.pair)
        with self.assertRaises(PermissionError):
            self.record(self.a,evidence='new')

    # ------------------------=
    # FUNC: test_semantic_context
    # DESC: Preserve exact bindings and context, even in the presence of a much stronger related vote.
    # ------------------=
    def test_semantic_context(self):
        from dam_learning import observation
        records = [observation('r:lookup','s:4','study','semantic',('large','volume'),True,'unit')]
        records += [observation('r:lookup','s:7','study','semantic',('big','volume'),True,'alias'+str(i))
                    for i in range(12)]
        self.a.learn(0,records,attest(self.keys['verified'],'a',0,records))
        idx = Index(self.a.store)
        self.assertEqual(set(idx.query('study',('large','volume')).biases('r:lookup')),{'s:4'})
        for q in [('not','large','volume'),('large','distance'),('volume','large')]:
            self.assertFalse(idx.query('study',q).biases('r:lookup'))
        self.assertFalse(idx.query('other',('big','volume')).biases('r:lookup'))

    # ------------------------=
    # FUNC: test_pin_rejection
    # DESC: Reject a mismatched base digest or modified journal implementation pin.
    # ------------------=
    def test_pin_rejection(self):
        import reader_release
        with self.assertRaises(ValueError):
            reader_release.security_pins({'dam.py':'0'*64})
        file = reader_release.ROOT/'dam-security-v2.json'
        data = json.loads(file.read_bytes())
        data['dam.py'][1] = '1'*64
        with patch.object(Path,'read_bytes',return_value=canonical(data)):
            with self.assertRaises(ValueError):
                reader_release.security_pins({})
