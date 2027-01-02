"""Replay production inference and isolate the new specialist from all other checkpoint bytes."""
from archive_paths import run_file
from copy import deepcopy
import unittest
import torch
from standard import ROOT, BIN, read, digest, probe
from versions import paths,index_gain
from reason_transfer import control
import path_transfer as suite

class Transfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Bind the release and its predecessor to immutable assessment evidence.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        versions=read(ROOT/'artifacts/versions.json')['versions']
        cls.entry=versions['0.11.0']
        cls.parent=versions['0.10.0']
        cls.bank=paths(cls.entry)[0]
        path=ROOT/'bench/results/releases/0.11.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('unverified assessment')
        cls.report=read(path)
        cls.cmd=[BIN/'assess',run_file(cls.bank),cls.bank/'core.bin',cls.entry['bank']]

    # ------------------------=
    # FUNC: test_index_gate
    # DESC: Require the gain in every mode and reject altered scores even if they claim success.
    # ------------------=
    def test_index_gate(self):
        index_gain(self.parent,self.report,'0.10.0')
        trial=deepcopy(self.report)
        form=trial['forms'][-1]
        form['after']['assisted']['human']=deepcopy(form['before']['assisted']['human'])
        with self.assertRaises(ValueError):
            index_gain(self.parent,trial,'0.10.0')
        form['after']['assisted']['human']['scores']['total']['norm_score']=145
        with self.assertRaises(ValueError):
            index_gain(self.parent,trial,'0.10.0')

    # ------------------------=
    # FUNC: test_transfer
    # DESC: Replay every new margin and weight substitution and verify distinct one-step inputs.
    # ------------------=
    def test_transfer(self):
        qs=[q for s in suite.locked_forms() for _,q,_,_ in s]
        margins=[x for t in self.report['path_transfer']['forms'] for x in t['margins']['after_unassisted']]
        self.assertEqual(probe(self.cmd,'binary',qs,1),margins)
        self.assertEqual(control(paths(self.parent)[0],self.bank,suite),self.report['weight_control'])
        bank=torch.load(self.bank/'state.pt',map_location='cpu',weights_only=True)
        route=self.report['bank']['walk']['routes'][0]
        cases=bank['walk'][route]['pairs']
        self.assertEqual(tuple(cases.unique(dim=0).shape),(24576,12))
        self.assertTrue(torch.equal((cases==3).any(1).long(),bank['walk'][route]['labels']))

    # ------------------------=
    # FUNC: test_cycles
    # DESC: Check unseen lengths, self-reachability, disconnected graphs and both answer positions.
    # ------------------=
    def test_cycles(self):
        cases=[]
        for steps in range(17):
            for i,vertex in enumerate('AZM'):
                for bounded in (True,False):
                    for swap in (True,False):
                        expect=(steps>=i if bounded else steps%3==i)
                        limit='at most' if bounded else 'exactly'
                        q=f'Edges: A->Z,Z->M,M->A,Q->Q. Can I reach {vertex} from A in {limit} {steps} steps?'
                        cases.append((q+(suite.REVERSE if swap else suite.SUFFIX),expect!=swap))
        margins=probe(self.cmd,'binary',[q for q,_ in cases],1)
        self.assertTrue(all(v!=0 and (v>0)==expect for v,(_,expect) in zip(margins,cases,strict=True)))

if __name__=='__main__':
    unittest.main()
