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
