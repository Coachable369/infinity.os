"""Replay the paired assessment, control, corpus exclusion and ordinary native responses."""
from archive_paths import run_file
import os
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch
import torch
import fluid_transfer as suite
import contrast_generalization as extra
import random
from reason_transfer import control
from standard import BIN, ROOT, audit, digest, locked, probe, read
from chat import run
from quality import vocabulary
from versions import paths, validate

class FluidTransfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Authenticate the specific release and its direct parent independently of the active pointer.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        versions=read(ROOT/'artifacts/versions.json')['versions']
        cls.entry=versions['0.9.0']
        cls.parent=dict(promoted='0.8.0',versions={'0.8.0':versions['0.8.0']})
        cls.base=paths(versions['0.8.0'])[0]
        cls.bank,model=paths(cls.entry)
        path=ROOT/'bench/results/releases/0.9.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('unverified evidence')
        cls.report=read(path)
        cls.cmd=[BIN/'assess',run_file(model),cls.bank/'core.bin',cls.entry['bank']]
        cls.sheets=suite.locked_forms()

    # ------------------------=
    # FUNC: test_replay
    # DESC: Recompute every candidate and control decision and exclude duplicate tokenized inputs.
    # ------------------=
    def test_replay(self):
        prompts=[q for sheet in self.sheets for _,q,_,_ in sheet]
        values=probe(self.cmd,'binary',prompts,1)
        expected=[v for trial in self.report['fluid_transfer']['forms'] for v in trial['margins']['after_unassisted']]
        self.assertEqual(values,expected)
        self.assertEqual(control(self.base,self.bank,suite),self.report['weight_control'])
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
            self.assertEqual(audit(locked(Path(path)),prompts,self.report['bank'])['overlap'],0)

    # ------------------------=
    # FUNC: test_edges
    # DESC: Verify no test pair entered the new contrast optimizer or calibration split.
    # ------------------=
    def test_edges(self):
        meta=self.report['bank']
        source=ROOT/'runs'/meta['language']['build']/'meaning.pt'
        self.assertEqual(digest(source),meta['language']['optimizer_sha256'])
        vocab=torch.load(source,map_location='cpu',weights_only=True)['vocab']
        self.assertEqual(digest(self.bank/'state.pt'),self.entry['optimizer'])
        saved=torch.load(self.bank/'state.pt',map_location='cpu',weights_only=True)['fluid']

        route=meta['fluid']['routes'][2]
        seen={frozenset((vocab[a],vocab[b])) for a,b in saved[route]['pairs'].tolist()}
        for sheet in self.sheets:
            for kind,q,_,_ in sheet:
                if kind=='contrast':
                    words=q.partition('?')[0].split()
                    self.assertNotIn(frozenset([words[1],words[5 if words[0]=='Is' else 3]]),seen)
        for lines in extra.CASES.values():
            for pair in lines.splitlines():
                self.assertNotIn(frozenset(pair.split()),seen)

    # ------------------------=
    # FUNC: test_generalization
    # DESC: Check semantic specificity separately from distinguishing synonyms from opposites.
    # ------------------=
    def test_generalization(self):
        path=ROOT/'bench/results/contrast-generalization-hermes.json'
        self.assertEqual(digest(path),'617e3b61f3a77483d642dafefd24bd472f2500a36e0cc5061a1d6d3b0f4b6a06')
        actual=extra.acceptance(self.base,self.bank)
        self.assertEqual(actual,self.report['contrasts'])
        for k,n in actual['scores']['after'].items():
            self.assertGreaterEqual(n,max(18,actual['scores']['before'][k]))

    # ------------------------=
    # FUNC: test_longer
    # DESC: Check renamed transformations and small corruptions at 12 through 18 positions.
    # ------------------=
    def test_longer(self):
        rng=random.Random(9280017)
        cases=[]
        for n in range(12,19):
            for _ in range(16):
                a=rng.sample('abcdefghijklmnopqrstuvwxyz0123456789',2*n)[:n]
                b=rng.sample(sorted(set('abcdefghijklmnopqrstuvwxyz0123456789')-set(a)),n)
                order=rng.sample(range(n),n)
                x=[a[j] for j in order]
                y=[b[j] for j in order]
                for yes in [True,False]:
                    if not yes:
                        i,j=rng.sample(range(n),2)
                        y[i],y[j]=y[j],y[i]
                    q='{} maps to {}. Does {} map to {}?'.format(*(' '.join(s) for s in (a,x,b,y)))
                    cases.append(q+suite.SUFFIX)
        values=probe(self.cmd,'binary',cases,1)
        self.assertTrue(all(v*(-1)**i>0 for i,v in enumerate(values)))

    # ------------------------=
    # FUNC: test_gate
    # DESC: Reject damaged controls, missing forms, lost coverage or an incorrect reference.
    # ------------------=
    def test_gate(self):
        with patch.object(suite,'locked_forms',return_value=self.sheets):
            validate(self.parent,'0.9.0',self.entry,self.report)
            for i in range(8):
                trial=deepcopy(self.report)
                if i==0:
                    del trial['weight_control']
                elif i==1:
                    trial['weight_control']['margins'][:120]=[0.]*120
                elif i==2:
                    trial['weight_control']['changed'].pop()
                elif i==3:
                    trial['fluid_transfer']['forms'][0]['scores']['after_augmented']['contrast']['answered']-=1
                elif i==4:
                    trial['fluid_transfer']['forms'][1]['margins']['Hermes'][0]=0
                elif i==5:
                    trial['bank']['fluid']['routes'].pop()
                elif i==6:
                    trial['bank']['optimizer_sha256']=self.parent['versions']['0.8.0']['optimizer']
                else:
                    del trial['contrasts']
                with self.assertRaises(ValueError):
                    validate(self.parent,'0.9.0',self.entry,trial)

    # ------------------------=
    # FUNC: test_native
    # DESC: Verify unadorned natural inputs through the normal CLI with no supplied alternatives.
    # ------------------=
    def test_native(self):
        cases=['a b c maps to b c a. Does d e f map to e f d?',
               'a b c maps to b c a. Does d e f map to e d f?',
               'Series: 1, 2, 4, 8, 16. Is 32 next?',
               'Series: 1, 2, 4, 8, 16. Is 33 next?',
               'Are hot and cold opposites?', 'Are cat and pencil opposites?']
        ids=vocabulary('recall')
        with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(self.cmd[1]),ARIAES_RECALL_BANK=str(self.cmd[2]),
                        ARIAES_RECALL_SHA256=self.entry['bank']):
            rows=run('recall',[[[q]] for q in cases],quiet=True)['rows']
        self.assertEqual([r['class_id'] for r in rows if r['complete']],[ids['yes'],ids['no']]*3)

if __name__=='__main__':
    unittest.main()
