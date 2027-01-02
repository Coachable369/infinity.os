"""Replay the paired assessment, control, corpus exclusion and ordinary native responses."""
from archive_paths import run_file
import os
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch
import torch
import concept_transfer as suite
from reason_transfer import control
from standard import BIN, ROOT, audit, digest, locked, probe, read
from chat import run
from quality import vocabulary
from versions import paths, validate

class ConceptTransfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Authenticate the specific release and its direct parent independently of the active pointer.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        versions=read(ROOT/'artifacts/versions.json')['versions']
        cls.entry=versions['0.8.0']
        cls.parent=dict(promoted='0.7.0',versions={'0.7.0':versions['0.7.0']})
        cls.base=paths(versions['0.7.0'])[0]
        cls.bank,model=paths(cls.entry)
        path=ROOT/'bench/results/releases/0.8.0/assessment.json'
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
        expected=[v for trial in self.report['concepts']['forms'] for v in trial['margins']['after_unassisted']]
        self.assertEqual(values,expected)
        self.assertEqual(control(self.base,self.bank,suite),self.report['weight_control'])
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
            self.assertEqual(audit(locked(Path(path)),prompts,self.report['bank'])['overlap'],0)

    # ------------------------=
    # FUNC: test_edges
    # DESC: Verify neither orientation of a test pair appeared in either new lexical optimizer or calibration split.
    # ------------------=
    def test_edges(self):
        meta=self.report['bank']
        source=ROOT/'runs'/meta['language']['build']/'meaning.pt'
        self.assertEqual(digest(source),meta['language']['optimizer_sha256'])
        vocab=torch.load(source,map_location='cpu',weights_only=True)['vocab']
        self.assertEqual(digest(self.bank/'state.pt'),self.entry['optimizer'])
        saved=torch.load(self.bank/'state.pt',map_location='cpu',weights_only=True)['concepts']
        _,choice,category=meta['concepts']['routes']
        seen={frozenset((vocab[a],vocab[x])) for a,b,c in saved[choice]['pairs'].tolist() for x in (b,c)}
        quads={frozenset(vocab[i] for i in row) for row in saved[category]['pairs'].tolist()}
        held=set()
        for sheet in self.sheets:
            for kind,q,_,yes in sheet:
                w=q.partition('?')[0].replace(',','').split()
                if kind=='semantic_choice':
                    held.add(frozenset((w[1],w[6 if yes else 9])))
                if kind=='category_transfer':
                    self.assertNotIn(frozenset(w[i] for i in (1,6,7,9)),quads)
        self.assertEqual(len(held),96)
        self.assertFalse(held & seen)

    # ------------------------=
    # FUNC: test_gate
    # DESC: Reject damaged controls, missing forms, lost coverage or an incorrect reference.
    # ------------------=
    def test_gate(self):
        with patch.object(suite,'locked_forms',return_value=self.sheets):
            validate(self.parent,'0.8.0',self.entry,self.report)
            for i in range(7):
                trial=deepcopy(self.report)
                if i==0:
                    del trial['weight_control']
                elif i==1:
                    trial['weight_control']['margins'][:120]=[0.]*120
                elif i==2:
                    trial['weight_control']['changed'].pop()
                elif i==3:
                    trial['concepts']['forms'][0]['scores']['after_augmented']['category_transfer']['answered']-=1
                elif i==4:
                    trial['concepts']['forms'][1]['margins']['Hermes'][0]=0
                elif i==5:
                    trial['bank']['concepts']['routes'].pop()
                else:
                    trial['bank']['optimizer_sha256']=self.parent['versions']['0.7.0']['optimizer']
                with self.assertRaises(ValueError):
                    validate(self.parent,'0.8.0',self.entry,trial)

    # ------------------------=
    # FUNC: test_native
    # DESC: Exercise ordinary prompts, changed wording, symbol renaming and reversed alternatives.
    # ------------------=
    def test_native(self):
        cases=[
            '{a,b} and {b,c} yield {b}. {1,2} and {2,3} yield {2}. Do both use the same rule?',
            '{a,b} and {b,c} yield {b}. {1,2} and {2,3} yield {1,2,3}. Do both use the same rule?',
            'Is joyful more similar to happy than to engine?',
            'Is joyful more similar to engine than to happy?',
        ]
        ids=vocabulary('recall')
        with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(self.cmd[1]),ARIAES_RECALL_BANK=str(self.cmd[2]),
                        ARIAES_RECALL_SHA256=self.entry['bank']):
            rows=run('recall',[[[q]] for q in cases],quiet=True)['rows']
        self.assertEqual([r['class_id'] for r in rows if r['complete']],[ids['yes'],ids['no']]*2)

if __name__=='__main__':
    unittest.main()
