"""Bounded memory and pathway behavior, exercised with disposable profile secrets."""
from dataclasses import replace
import secrets
import tempfile
import unittest
from pathlib import Path

from dam import Store, Memory, RIGHTS, sketch, vector, LIMIT

ROOT = Path(__file__).resolve().parent

class Checks(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Isolate all persistent test data below the ignored research runs directory.
    # ------------------=
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(dir=ROOT/'runs')
        self.addCleanup(tmp.cleanup)
        self.root,self.key = Path(tmp.name),secrets.token_bytes(32)
        self.db = self.open()
        self.m = Memory('s:14','b:causal','physics','causal',('glass','fall'),sketch(('glass','fall')),
                        'verified','trial',1,0,.9,.1,1)

    # ------------------------=
    # FUNC: open
    # DESC: Issue one isolated host grant and release it at test completion.
    # ------------------=
    def open(self,user='lab',rights=RIGHTS):
        db = Store(self.root,user,self.key,rights)
        self.addCleanup(db.close)
        return db

    # ------------------------=
    # FUNC: test_store
    # DESC: Reopen a durable row, reject races, unauthorized writes, cross-profile access and altered payloads.
    # ------------------=
    def test_store(self):
        self.db._commit(0,1,[self.m])
        self.db.close()
        db = self.open()
        self.assertEqual(db.snapshot(),(1,1,(self.m,)))
        self.assertEqual(self.open('other').snapshot(),(0,0,()))
        with self.assertRaises(ValueError):
            db._commit(0,2,[])
        with self.assertRaises(PermissionError):
            self.open(rights=('read',))._commit(1,2,[])
        db.db.execute('UPDATE memory SET data=?',(b'[]',))
        with self.assertRaises(ValueError):
            db.snapshot()

    # ------------------------=
    # FUNC: test_bounds
    # DESC: Enforce representation, model identity and storage limits without a partial commit.
    # ------------------=
    def test_bounds(self):
        for m in (replace(self.m,junction='s:512'),replace(self.m,embedding='00'*128),
                  replace(self.m,confidence=float('nan')),replace(self.m,origin='model')):
            with self.assertRaises(ValueError):
                self.db._commit(0,1,[m])
        with self.assertRaises(ValueError):
            self.db._commit(0,1,[self.m]*(LIMIT+1))
        with self.assertRaises(ValueError):
            vector([0]*128)
        self.assertEqual(self.db.snapshot()[0],0)

    # ------------------------=
    # FUNC: test_activation
    # DESC: Exercise new links in real ACF traversal and prove they never authorize a factual answer.
    # ------------------=
    def test_activation(self):
        from acf.engine import Fabric,Goal
        from acf.native import Native
        from dam_route import Index,activated
        native = Native()
        self.addCleanup(native.close)
        f = Fabric(native)
        terms = ('newkey42',)
        m = replace(self.m,junction='c:newkey42',decision='c:newresult49',terms=terms,embedding=sketch(terms))
        self.db._commit(0,1,[m,self.m])
        index = Index(self.db)
        goal = Goal(terms[0],('newresult49','foil47'),'choice','physics')
        prior = f.decide(goal)
        after = activated(f,goal,index)
        self.assertFalse(any(s.path[-1]==m.decision for s in prior.trace))
        self.assertTrue(any(s.path[-1]==m.decision for s in after.trace))
        self.assertIsNone(activated(f,replace(goal,output='recall'),index).index)
        self.assertEqual(self.db.snapshot()[0],1)

    # ------------------------=
    # FUNC: test_lookup
    # DESC: Distinguish context, negative credit, cross-domain discount and expired capabilities.
    # ------------------=
    def test_lookup(self):
        from dam_route import Index
        self.db._commit(0,1,[self.m,replace(self.m,decision='s:3',wins=0,losses=1),
                             replace(self.m,decision='p:check',kind='episodic')])
        i = Index(self.db)
        same = i.query('physics',self.m.terms).biases('s:14')
        other = i.query('geometry',self.m.terms).biases('s:14')
        self.assertGreater(same['b:causal'],other['b:causal'])
        self.assertLess(same['s:3'],0)
        self.assertNotIn('p:check',other)
        self.assertEqual(i.query('physics',('unrelated',)).biases('s:14'),{})
        q = i.query('physics',self.m.terms)
        self.db._commit(1,2,[])
        with self.assertRaises(ValueError):
            q.biases('s:14')
        self.db.close()
        with self.assertRaises(PermissionError):
            i.query('physics',self.m.terms)
