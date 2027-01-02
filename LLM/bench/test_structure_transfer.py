"""Validate the exact CPU model, cohort, optimizer lineage, and non-visible recall separately."""
from archive_paths import run_file
from copy import deepcopy
import random
import unittest
from pathlib import Path
import tempfile
import numpy as np
import torch
from standard import ROOT, BIN, read, digest, probe, audit, locked
from versions import paths, validate, index_gain
from reason_transfer import control
import structure_transfer as suite
from pose import cameras

class StructureTransfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Pin the signed-off candidate and its immediate predecessor for repeatable acceptance.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        versions=read(ROOT/'artifacts/versions.json')['versions']
        cls.entry=versions['0.10.0']
        cls.parent=versions['0.9.0']
        cls.bank=paths(cls.entry)[0]
        path=ROOT/'bench/results/releases/0.10.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('unverified assessment')
        cls.report=read(path)
        cls.cmd=[BIN/'assess',run_file(cls.bank),cls.bank/'core.bin',cls.entry['bank']]

    # ------------------------=
    # FUNC: test_gate
    # DESC: Replay every domain and reject a tied index and a falsified score on one mode.
    # ------------------=
    def test_gate(self):
        validate(dict(promoted='0.9.0',versions={'0.9.0':self.parent}),'0.10.0',self.entry,self.report)
        trial=deepcopy(self.report)
        arm=trial['forms'][-1]
        arm['after']['assisted']['human']=deepcopy(arm['before']['assisted']['human'])
        with self.assertRaises(ValueError):
            index_gain(self.parent,trial)
        arm['after']['assisted']['human']['scores']['total']['norm_score']=145
        with self.assertRaises(ValueError):
            index_gain(self.parent,trial)

    # ------------------------=
    # FUNC: test_replay
    # DESC: Check held-out lengths, native logits, unchanged training exclusions and parent substitution.
    # ------------------=
    def test_replay(self):
        prompts=[q for sheet in suite.locked_forms() for _,q,_,_ in sheet]
        expected=[v for t in self.report['structure_transfer']['forms'] for v in t['margins']['after_unassisted']]
        self.assertEqual(probe(self.cmd,'binary',prompts,1),expected)
        self.assertEqual(control(paths(self.parent)[0],self.bank,suite),self.report['weight_control'])
        state=torch.load(self.bank/'state.pt',map_location='cpu',weights_only=True)
        route=self.report['bank']['structure']['routes'][0]
        pairs=state['structure'][route]['pairs']
        self.assertLess(int(pairs[:,0].max()),10)
        self.assertTrue(all(q.count(',')>=18 for q in prompts))
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
            self.assertEqual(audit(locked(Path(path)),prompts,self.report['bank'])['overlap'],0)

    # ------------------------=
    # FUNC: test_projection_layout
    # DESC: Check each stored camera against the axes used to create the occupancy atlas.
    # ------------------=
    def test_projection_layout(self):
        info=self.report['bank']['structure']
        n,m=info['shapes'],info['poses']
        frames=np.memmap(run_file(self.bank),offset=24+18*n*m+33*n,mode='r',dtype='<f4',shape=(m,2,3))
        np.testing.assert_array_equal(frames,cameras().transpose(0,2,1))
        np.testing.assert_allclose(frames@frames.transpose(0,2,1),np.tile(np.eye(2),(m,1,1)),atol=1e-6)

    # ------------------------=
    # FUNC: test_noise
    # DESC: Require noninferiority on each unseen branching and surface texture challenge.
    # ------------------=
    def test_noise(self):
        from structure_blind import challenge, seal
        for name in ('texture','replication'):
            evidence=read(ROOT/f'bench/results/releases/0.10.0/{name}.json')
            for kind,sheet in challenge(evidence['seed']).items():
                panel=evidence['panels'][kind]
                self.assertEqual(seal(sheet),panel['key'])
                margins=probe(self.cmd,'binary',[q for q,_ in sheet],1)
                self.assertEqual(margins,panel['0.10.0']['margins'])
                correct=sum((v>0)==label and v!=0 for v,(_,label) in zip(margins,sheet,strict=True))
                self.assertGreaterEqual(correct,panel['0.9.0']['correct'])

    # ------------------------=
    # FUNC: test_novel_lengths
    # DESC: Use signed inputs and ties beyond the lengths of both training and all registered forms.
    # ------------------=
    def test_novel_lengths(self):
        rng=random.Random(416003)
        questions=[]
        truth=[]
        for n in range(17,26):
            a=rng.choices(range(-9,10),k=n)
            for b in [[x*2-3 for x in a],[-x for x in a]]:
                for rule in ['rank order','contour']:
                    x,y=[','.join(map(str,v)) for v in (a,b)]
                    questions.append(f'Do {x} and {y} have the same {rule}? A) No B) Yes')
                    truth.append(b==[-v for v in a])
        values=probe(self.cmd,'binary',questions,1)
        self.assertEqual([v>0 for v in values],truth)
        self.assertTrue(all(v!=0 for v in values))

if __name__=='__main__':
    unittest.main()
