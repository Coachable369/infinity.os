"""Behavioral checks for local evidence, source isolation, numerical operations and inference bounds."""
import sys
import json
import os
import hashlib
from decimal import Decimal
from pathlib import Path
import subprocess
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from grounded import Library,MODEL,SELECTION,ROOT,Worker
from retrieval import Index,best_evidence,document_scores

class Grounding(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Start a native ranker and isolate inputs in a private build directory.
    # ------------------=
    def setUp(self):
        self.folder = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        self.folder.mkdir(exist_ok=True)
        self.path = self.folder/(self._testMethodName+'.txt')
        self.path.write_text('North inventory: 3.75 kg\n\nSouth inventory: 1.5 kg\nEast inventory: 6 L\n')
        self.worker = Worker(MODEL/'ariaes.bin',SELECTION['sha256'])
        self.addCleanup(self.worker.close)

    # ------------------------=
    # FUNC: test_cli
    # DESC: Exercise the public shell launcher from another directory and revalidate the source identity.
    # ------------------=
    def test_cli(self):
        proc = subprocess.run([ROOT/'ariaes','--grounded',self.path.name,'--json'],cwd=self.folder,
                              input=b'North inventory\nsum: North inventory | South inventory\n/quit\n',
                              capture_output=True,check=True)
        first,total = map(json.loads,proc.stdout.splitlines())
        self.assertTrue(first['matched'])
        self.assertIsNone(first["answer"])
        self.assertEqual(first['sources'][0]['line'],1)
        self.assertEqual([s['line'] for s in total['sources']],[1,3])
        self.assertEqual(Decimal(total['answer']),Decimal('5.25'))
        for source in total['sources']:
            self.assertEqual(bytes.fromhex(source['sha256']),hashlib.sha256(self.path.read_bytes()).digest())
            self.assertEqual(source['quote'].encode(),self.path.read_bytes().splitlines()[source['line']-1])

    # ------------------------=
    # FUNC: test_reject
    # DESC: Reject unsupported claims, mixed units, duplicate operands, conflicting records and controls.
    # ------------------=
    def test_reject(self):
        source = Library(self.path)
        for q in ('Venus rotation','sum: north inventory | north inventory','sum: north inventory | east inventory','sum: inventory | south',
                  'sum: north | minus','sum: south','sum: north | south |',''):
            result = source.ask(q,self.worker)
            self.assertFalse(result['matched'])
            self.assertIsNone(result['answer'])
            self.assertFalse(result['sources'])
        self.path.write_text('Room size: 2 m\nRoom size: 3 m\n')
        fresh = Library(self.path)
        self.assertFalse(fresh.ask('room size',self.worker)['matched'])
        self.assertFalse(fresh.ask('north inventory',self.worker)['matched'])
        self.path.write_bytes(b'\x1b[0m')
        with self.assertRaises(ValueError):
            Library(self.path)

    # ------------------------=
    # FUNC: test_worker
    # DESC: Compare cached full and bounded results across a 256-row frame boundary.
    # ------------------=
    def test_worker(self):
        index = Index(['blue red']*256+['red blue blue blue'])
        for margin in (0.,.08,5.):
            a,b = [best_evidence(index,'red blue',self.worker,SELECTION,margin,prune=v) for v in (True,False)]
            self.assertEqual(a[:2],b[:2])
            self.assertLessEqual(a[2],b[2])
        with self.assertRaises(ValueError):
            Worker(MODEL/'ariaes.bin','0'*64)
        with self.assertRaises(ValueError):
            self.worker.score(['a\tb'])

    # ------------------------=
    # FUNC: test_span
    # DESC: Distinguish local co-occurrence from distant matches while holding word frequency fixed.
    # ------------------=
    def test_span(self):
        index = Index(['map '+'blue '*31+'river','map '+'blue '*32+'river'])
        features = [[1.,0.,0.,0.]]*2
        first,last = document_scores(index,'map river',features,.25,.75)
        self.assertAlmostEqual(first,last)
        index = Index(['map '+'blue '*30+'river','map '+'blue '*31+'river'])
        first,last = document_scores(index,'map river',features,.25,.75)
        self.assertGreater(first,last)

    # ------------------------=
    # FUNC: test_long_form
    # DESC: Long records must succeed without access to the failed neural transfer route.
    # ------------------=
    def test_long_form(self):
        self.path.write_text('North inventory '+('blue '*48)+'\nNorth inventory inventory\n')
        library = Library(self.path)
        result = library.ask('north inventory',None)
        self.assertTrue(result['matched'])
        self.assertEqual(result['sources'][0]['line'],2)

if __name__=='__main__':
    unittest.main()
