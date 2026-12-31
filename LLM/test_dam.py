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
