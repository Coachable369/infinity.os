"""Typed behavioral checks for the CPU arbitration profile."""
import unittest
from aca_graph import Branches,Language,equivalent
from nsg import models

class GraphChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_branches
    # DESC: Branches are independent, bounded and cannot invent resolutions to ambiguity.
    # ------------------=
    def test_branches(self):
        pair=models()
        pool=Branches(Language(pair),pair)
        rows=pool.candidates('Tess is slower than Lia. Is Lia faster than Tess?')
        self.assertTrue(rows[0].result.value)
        self.assertEqual(rows[0].discourse.scene.query.kind,'faster')
        self.assertTrue(rows[0].audit()['proof'])
        self.assertLessEqual(len(rows),5)
        self.assertIsNot(rows[0].discourse,rows[1].discourse)
        self.assertFalse(pool.cache)
        with self.assertRaises(ValueError):
            pool.candidates('Hi',budget=6)
        amb=pool.candidates('Guy is a doctor. Leo is a writer. He owns Ted. Does Leo own Ted?')
        self.assertFalse(any(c.viable for c in amb))

class VerifiedChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_verified
    # DESC: Verify changing credit, stale invalidation, replay protection and bounded imports.
    # ------------------=
    def test_verified(self):
        import tempfile,secrets
        from dam import Store,RIGHTS
        from dam_learning import Learner,attest
        from aca_memory import feedback,Expertise
        pair=models()
        c=Branches(Language(pair),pair).candidates('Kay is above Rae. Is Kay above Rae?')[0]
        with tempfile.TemporaryDirectory() as root:
            key,share=secrets.token_bytes(32),secrets.token_bytes(32)
            a,b=[Store(root,user,secrets.token_bytes(32),RIGHTS) for user in ('first','second')]
            self.addCleanup(a.close)
            self.addCleanup(b.close)
            src,dst=[Learner(db,{'verified':key},lambda x,y:len(y)<12) for db in (a,b)]
            empty=Expertise(a)
            yes=[feedback(c,True,'proof')]
            with self.assertRaises(PermissionError):
                src.learn(0,yes,'bad')
            src.learn(0,yes,attest(key,'first',0,yes))
            with self.assertRaises(ValueError):
                empty.credit(c)
            self.assertGreater(Expertise(a).credit(c),0.)
            self.assertEqual(Expertise(b).credit(c),0.)
            self.assertEqual(Expertise(a,'other').credit(c),0.)
            packet=src.export({'proof'},'second',0,share)
            with self.assertRaises(PermissionError):
                dst.receive(packet,'wrong',share)
            dst.receive(packet,'first',share)
            self.assertGreater(Expertise(b).credit(c),0.)
            with self.assertRaises(PermissionError):
                dst.receive(packet,'first',share)
            bad=[feedback(c,False,'negative'+str(i)) for i in range(2)]
            src.learn(1,bad,attest(key,'first',1,bad))
            self.assertLess(Expertise(a).credit(c),0.)
            src.rollback(2,1)
            self.assertGreater(Expertise(a).credit(c),0.)

class IntegratedChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_runtime
    # DESC: Assert conversation, controlled activation and replay at the standard reader boundary.
    # ------------------=
    def test_runtime(self):
        from aca_reader import Arbitration
        from nsg_reader import open_reader
        r=Arbitration(open_reader(),models())
        self.addCleanup(r.close)
        r.respond('Ira is above Pam.')
        r.respond('Pam is above Sal.')
        v=r.respond('Is Sal above Ira?')
        self.assertIs(v['value'],False)
        self.assertTrue(v['specialists'] and v['branches'])
        self.assertLessEqual(len(v['specialists']),4)
        r.respond('/reset')
        self.assertNotIn('value',r.respond('Is Sal above Ira?'))
        q='Ian is faster than Tom. Is Tom faster than Ian? A) No B) Yes Answer A or B.'
        margins=r.batch([q,q])
        self.assertGreater(margins[0],0.)
        self.assertEqual(margins[0],margins[1])
        self.assertEqual(margins,r.parent.batch([q,q]))
        self.assertTrue(all(not t['called'] and not t['changed'] for t in r.traces))
        self.assertTrue(r.decide(q)[2]['called'])
        t=r.respond('Ali is above Kal. Kal is above Ali. Is Ali above Kal?')
        self.assertNotIn('value',t)
        self.assertIsNone(t['selected'])

    # ------------------------=
    # FUNC: test_dispatch_revision
    # DESC: Even a bypassed batch must reject a revoked profile.
    # ------------------=
    def test_dispatch_revision(self):
        from aca_reader import Arbitration
        from nsg_reader import open_reader
        from dam import Store,RIGHTS
        from dam_learning import Learner,attest
        from ali_vocab import proposal
        import tempfile,secrets
        with tempfile.TemporaryDirectory() as root:
            key=secrets.token_bytes(32)
            db=Store(root,'host',secrets.token_bytes(32),RIGHTS)
            self.addCleanup(db.close)
            r=Arbitration(open_reader(),models(),db)
            self.addCleanup(r.close)
            q='Which one? A) cat B) dog Answer A or B.'
            self.assertEqual(r.batch([q]),r.parent.batch([q]))
            self.assertFalse(r.traces[0]['called'])
            events=[proposal('glide','above','confirmed')]
            Learner(db,{'verified':key},lambda x,y:len(y)<3).learn(0,events,attest(key,'host',0,events))
            with self.assertRaises(ValueError):
                r.batch([q])
            with self.assertRaises(ValueError):
                r.batch(['z'*8193])
