"""Replay published numeric decisions and exercise the native voxel path on independent inputs."""
from archive_paths import run_file
from copy import deepcopy
import random
import unittest
from unittest.mock import patch
from pathlib import Path
import tempfile
import depth
from standard import BIN, ROOT, read, digest, probe, audit, locked
from versions import validate, paths

class Depth(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Authenticate the release files and rebuild the independent test inventory.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        store=read(ROOT/'artifacts/versions.json')
        cls.entry=store['versions']['0.4.0']
        cls.registry=dict(promoted='0.3.0',versions={'0.3.0':store['versions']['0.3.0']})
        path=ROOT/'bench/results/releases/0.4.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('changed evidence')
        cls.report=read(path)
        cls.sheets=depth.locked_forms()
        cls.bank,cls.model=paths(cls.entry)
        cls.command=[BIN/'assess',run_file(cls.model),cls.bank/'core.bin',cls.entry['bank']]

    # ------------------------=
    # FUNC: test_rejection
    # DESC: Recalculate legacy and expanded gates and reject missing, reordered and tampered evidence.
    # ------------------=
    def test_rejection(self):
        with patch.object(depth,'locked_forms',return_value=self.sheets):
            validate(self.registry,'0.4.0',self.entry,self.report)
            for change in range(6):
                report=deepcopy(self.report)
                rows=report['depth']['forms']
                if change==0:
                    del report['depth']
                elif change==1:
                    rows.reverse()
                elif change==2:
                    rows[1]['margins']['after_unassisted'][0]=0
                elif change==3:
                    report['forms'][2]['after']['assisted']['human']['scores']['R']['raw']=-1
                elif change==4:
                    report['generation']['elapsed_ms']=[1.,2.]
                else:
                    rows[0]['scores']['after_augmented']['solid']['correct']-=1
                with self.assertRaises(ValueError):
                    validate(self.registry,'0.4.0',self.entry,report)

    # ------------------------=
    # FUNC: test_replay
    # DESC: Require balanced keys, disjoint tokenized training inputs and identical native predictions.
    # ------------------=
    def test_replay(self):
        questions=[]
        for sheet in self.sheets:
            for task,n in depth.FORM.items():
                for y in range(2):
                    for truth in range(2):
                        self.assertEqual(sum((k,label,t)==(task,y,truth) for k,q,label,t in sheet),n//4)
            questions.extend(q for _,q,_,_ in sheet)
        expected=[v for trial in self.report['depth']['forms'] for v in trial['margins']['after_unassisted']]
        self.assertEqual(probe(self.command,'binary',questions,1),expected)
        self.assertEqual(len(set(questions)),len(questions))
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as folder:
            result=audit(locked(Path(folder)),questions,self.report['bank'])
            self.assertEqual(result['overlap'],0)

    # ------------------------=
    # FUNC: test_unseen
    # DESC: Test all proper orientations, a chiral inverse, a missing cube and near-limit signed values.
    # ------------------=
    def test_unseen(self):
        rng=random.Random(73611)
        cells=[(0,0,0),(0,1,0),(0,2,0),(0,2,1),(1,2,1),(2,2,1),(3,2,1)]
        views=list(depth.rotate(cells))
        mirrored=list(depth.rotate([(-x,y,z) for x,y,z in cells]))
        self.assertTrue(set(views).isdisjoint(mirrored))
        prompts=[]
        correct=[]
        for shape,positive in [(views,True),(mirrored,False),(list(depth.rotate(cells[:-1])),False)]:
            for view in shape:
                lhs=';'.join(f'{x-32768},{y},{z}' for x,y,z in cells)
                rhs=depth.encode(rng,[view])
                for swapped in [True,False]:
                    prompt=f'Can rotating voxels align {lhs} and {rhs}? '
                    prompts.append(prompt+('A) No B) Yes' if swapped else 'A) Yes B) No'))
                    correct.append(positive!=swapped)
        scores=probe(self.command,'binary',prompts,1)
        self.assertTrue(all(abs(x)>1 for x in scores))
        self.assertEqual([v>0 for v in scores],correct)

if __name__=='__main__':
    unittest.main()
