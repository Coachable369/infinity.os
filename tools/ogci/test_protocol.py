"""Behavioral checks on the benchmark protocol, independent of model accuracy."""
from collections import Counter
from pathlib import Path
import tempfile
import unittest
from bank import digest
from freeze import lock
from learning import paired
from retrieval import glossary,seal
from run import grouped
from score import correct,load,profile
from screen import compare

class Protocol(unittest.TestCase):
    # ------------------------=
    # FUNC: setUp
    # DESC: Generate a disposable, isolated internal form.
    # ------------------=
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path=Path(self.temp.name)/'form'
        lock(self.path)
        self.pin=digest(self.path/'lock.json')
        self.info,self.keys=load(self.path,self.pin)

    # ------------------------=
    # FUNC: test_split
    # DESC: Verify exposure, family disjointness, difficulty and key balance.
    # ------------------=
    def test_split(self):
        final=[x for x in self.keys if x['split']=='final']
        self.assertEqual(Counter(x['faculty'] for x in final).most_common()[-1][1],200)
        self.assertEqual(len({x['family'] for x in final}),48)
        self.assertEqual(set(Counter((x['family'],x['key']) for x in final).values()),{25})
        self.assertEqual(set(Counter((x['family'],x['tier']) for x in final).values()),{10})
        for split in ['dev','validation']:
            self.assertTrue({x['family'] for x in final}.isdisjoint(x['family'] for x in self.keys if x['split']==split))

    # ------------------------=
    # FUNC: test_policies
    # DESC: Recover known limits for an oracle, fixed position, and abstention.
    # ------------------=
    def test_policies(self):
        for policy,expected,both in [(None,2400,240),(1,1200,0),(0,0,0)]:
            pred=[1-2*x['key'] if policy is None else policy for x in self.keys]
            result=profile(self.keys,dict(predictions=pred,resources={}))
            self.assertEqual(result['correct'],expected)
            self.assertEqual(result['orders']['both'],both)
            self.assertEqual(result['ogci'][0],round(expected/24,4))
            self.assertEqual(result['orders']['invariant'],both)

    # ------------------------=
    # FUNC: test_integrity
    # DESC: Refuse partial, non-finite and modified answer data.
    # ------------------=
    def test_integrity(self):
        for values in [[1.], [float('nan')]*len(self.keys),[True]*len(self.keys)]:
            with self.assertRaises(ValueError):
                correct(self.keys,values)
        (self.path/'keys.json').write_text('[]')
        with self.assertRaises(ValueError):
            load(self.path,self.pin)

    # ------------------------=
    # FUNC: test_partition
    # DESC: Preserve every prompt in order and isolate open generations.
    # ------------------=
    def test_partition(self):
        samples=[('α'*190,0)]*80+[('q',12),('a',1),('b',0)]
        parts=list(grouped(samples,32))
        self.assertEqual(sum(parts,[]),samples)
        self.assertTrue(all(len(g)==1 if any(n for q,n in g) else len(g)<=32 and sum(len(q.encode()) for q,n in g)<=5200 for g in parts))

    # ------------------------=
    # FUNC: test_pairing
    # DESC: Verify effect sign and exact ties under block resampling.
    # ------------------=
    def test_pairing(self):
        stats=paired(dict(full=[1]*128,other=[0]*128,equal=[1]*128))
        self.assertEqual(stats['other/all']['effect'],[100]*3)
        self.assertEqual(stats['equal/transfer']['holm'],1.)
        self.assertEqual(stats['other/all']['recovered'],128)

    # ------------------------=
    # FUNC: test_data
    # DESC: Confirm both teacher and query identity against the established language study.
    # ------------------=
    def test_data(self):
        terms,queries=glossary()
        self.assertEqual(len(terms),128)
        self.assertEqual(seal(queries),'c09f6f05202ecdb760e1b78883f46fdc83fa4bc039c59827a7acc50be39ebc5a')
        self.assertEqual(seal(list(terms.items())),'cf6f6a3627a50dfaf846f4cfa4b9111979a9c13876a6a8b85c7f9c6e351fc1f8')

    # ------------------------=
    # FUNC: test_screen
    # DESC: Detect repeated structure with changed numbers and withheld answer positions.
    # ------------------=
    def test_screen(self):
        r=compare(['Add 8 plus 7. A) 5 B) 15','Add 9 plus 4.'],['Add 8 plus 7. A) 15 B) 5'])
        self.assertEqual((r['exact'],r['masked'],len(r['near'])),(1,2,2))

if __name__=='__main__':
    unittest.main()
