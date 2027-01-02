"""Independent native release replay and exhaustive cube-net coverage."""
from archive_paths import run_file
import random
import tempfile
import unittest
from contextlib import ExitStack
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch
import depth
import induction
import geometry_transfer as geometry
from standard import ROOT, BIN, audit, digest, locked, probe, read
from versions import paths, validate
from test_induction import visual_check

class GeometryTransfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Resolve only the exact registered bank and authenticate published numeric evidence.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        data=read(ROOT/'artifacts/versions.json')
        cls.entry=data['versions']['0.6.0']
        cls.parent=dict(promoted='0.5.0',versions={'0.5.0':data['versions']['0.5.0']})
        path=ROOT/'bench/results/releases/0.6.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('evidence digest mismatch')
        cls.report=read(path)
        cls.bank,model=paths(cls.entry)
        cls.cmd=[BIN/'assess',run_file(model),cls.bank/'core.bin',cls.entry['bank']]
        cls.sheets=geometry.locked_forms()

    # ------------------------=
    # FUNC: test_gate
    # DESC: Reject missing forms, mislabeled references, reduced coverage and invalid decision evidence.
    # ------------------=
    def test_gate(self):
        with ExitStack() as stack:
            for suite in (depth,induction,geometry):
                stack.enter_context(patch.object(suite,'locked_forms',return_value=self.sheets if suite==geometry else suite.locked_forms()))
            validate(self.parent,'0.6.0',self.entry,self.report)
            for i in range(6):
                trial=deepcopy(self.report)
                rows=trial['geometry']['forms']
                if i==0:
                    del trial['geometry']
                elif i==1:
                    rows[0]['margins']['Hermes'][0]=0
                elif i==2:
                    rows[1]['scores']['after_augmented']['folding']['answered']-=1
                elif i==3:
                    rows[2]['margins']['after_unassisted']=[0.]*78
                elif i==4:
                    rows.reverse()
                else:
                    trial['generation']['elapsed_ms']=[3,4]
                with self.assertRaises(ValueError):
                    validate(self.parent,'0.6.0',self.entry,trial)

    # ------------------------=
    # FUNC: test_replay
    # DESC: Recompute native decisions from every fresh input and reject duplicate training prompts.
    # ------------------=
    def test_replay(self):
        qs=[q for rows in self.sheets for _,q,_,_ in rows]
        margins=[x for trial in self.report['geometry']['forms'] for x in trial['margins']['after_unassisted']]
        self.assertEqual(probe(self.cmd,'binary',qs,1),margins)
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
            self.assertEqual(audit(locked(Path(path)),qs,self.report['bank'])['overlap'],0)

    # ------------------------=
    # FUNC: test_folds
    # DESC: Independently cover every one-sided hexomino with repositioning and both label orders.
    # ------------------=
    def test_folds(self):
        rng=random.Random(917663)
        questions=[]
        expected=[]
        for good,family in enumerate(geometry.nets()):
            for cells in family:
                for n in [6,9,13,16]:
                    grid=geometry.paint(cells,n,rng)
                    for swap in [False,True]:
                        suffix=geometry.REVERSE if swap else geometry.SUFFIX
                        questions.append(f'Will {grid} fold to make a cube?'+suffix)
                        expected.append(good!=swap)
        values=probe(self.cmd,'binary',questions,1)
        self.assertEqual(len(values),480)
        self.assertTrue(all(abs(v)>1 for v in values))
        self.assertEqual([v>0 for v in values],expected)

    # ------------------------=
    # FUNC: test_new_chains
    # DESC: Hold out words, names, graph sizes, orientations and distractors from the locked evaluation.
    # ------------------=
    def test_new_chains(self):
        rng=random.Random(78542)
        questions=[]
        expected=[]
        for n in (3,8,10,16):
            for more,less in [('warmer','colder'),('wider','narrower'),('stronger','weaker')]:
                names=rng.sample(list('ABCDEFGHIJKLMNOPQRSTUVWXYZ'),n)
                facts=[(f'{x} is {more} than {y}' if rng.randrange(2) else f'{y} is {less} than {x}') for x,y in zip(names,names[1:])]
                rng.shuffle(facts)
                for truth,term in enumerate([less,more]):
                    for swap in [False,True]:
                        questions.append('. '.join(facts)+f'. Is {names[0]} {term} than {names[-1]}?'+(geometry.REVERSE if swap else geometry.SUFFIX))
                        expected.append(truth!=swap)
        values=probe(self.cmd,'binary',questions,1)
        self.assertTrue(all(abs(v)>1 for v in values))
        self.assertEqual([v>0 for v in values],expected)

    # ------------------------=
    # FUNC: test_permutations
    # DESC: Check new symbol alphabets, random permutations, single swaps and reversed choices.
    # ------------------=
    def test_permutations(self):
        rng=random.Random(724303)
        questions=[]
        expected=[]
        for n in (4,7,11,16):
            for _ in range(15):
                a,b=[rng.sample(list('ABCDEFGHIJKLMNOPQRSTUVWXYZ'),n) for _ in range(2)]
                order=rng.sample(range(n),n)
                left=' '.join(a[i] for i in order)
                for same in (True,False):
                    if not same:
                        i,j=rng.sample(range(n),2)
                        order[i],order[j]=order[j],order[i]
                    right=' '.join(b[i] for i in order)
                    for swap in (False,True):
                        questions.append(f'If {" ".join(a)} maps to {left} then {" ".join(b)} becomes {right}?'
                                         +(geometry.REVERSE if swap else geometry.SUFFIX))
                        expected.append(same!=swap)
        values=probe(self.cmd,'binary',questions,1)
        self.assertTrue(all(abs(v)>1 for v in values))
        self.assertEqual([v>0 for v in values],expected)

    # ------------------------=
    # FUNC: test_digit_retention
    # DESC: Verify all 10000 digit predictions still yield the same confusion matrix and pixel sensitivity.
    # ------------------=
    def test_digit_retention(self):
        prior=read(ROOT/'bench/results/releases/0.5.0/pixels.json')
        current=visual_check(self.bank)
        for metric in ('correct','confusion','permuted_correct','overlap'):
            self.assertEqual(prior[metric],current[metric])

if __name__=='__main__':
    unittest.main()
