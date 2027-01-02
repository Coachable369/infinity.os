"""Replay the paired assessment, control, corpus exclusion and ordinary native responses."""
from archive_paths import run_file
import os
import random
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch
import torch
import reason_transfer as suite
from standard import BIN, ROOT, audit, digest, locked, probe, read
from chat import run
from quality import vocabulary
from versions import paths, validate

class ReasonTransfer(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Authenticate the specific release and its direct parent independently of the active pointer.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        versions=read(ROOT/'artifacts/versions.json')['versions']
        cls.entry=versions['0.7.0']
        cls.parent=dict(promoted='0.6.0',versions={'0.6.0':versions['0.6.0']})
        cls.base=paths(versions['0.6.0'])[0]
        cls.bank,model=paths(cls.entry)
        path=ROOT/'bench/results/releases/0.7.0/assessment.json'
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
        expected=[v for trial in self.report['composition']['forms'] for v in trial['margins']['after_unassisted']]
        self.assertEqual(values,expected)
        self.assertEqual(suite.control(self.base,self.bank),self.report['weight_control'])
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
        saved=torch.load(self.bank/'state.pt',map_location='cpu',weights_only=True)['reasoning']
        seen={frozenset((vocab[a],vocab[b])) for j in meta['expert']['routes'][2:] for a,b in saved[j]['pairs'].tolist()}
        held=set()
        for sheet in self.sheets:
            for kind,q,_,_ in sheet:
                if kind in ('association','definition'):
                    words=q.partition('?')[0].split()
                    i,j={'Are':(1,3),'Would':(3,5),'In':(4,6),'Is':(1,5)}[words[0]]
                    held.add(frozenset((words[i],words[j])))
        self.assertEqual(len(held),224)
        self.assertFalse(held & seen)

    # ------------------------=
    # FUNC: test_gate
    # DESC: Reject damaged controls, missing forms, lost coverage or an incorrect reference.
    # ------------------=
    def test_gate(self):
        with patch.object(suite,'locked_forms',return_value=self.sheets):
            validate(self.parent,'0.7.0',self.entry,self.report)
            for i in range(5):
                trial=deepcopy(self.report)
                if i==0:
                    del trial['weight_control']
                elif i==1:
                    trial['weight_control']['margins'][:120]=[0.]*120
                elif i==2:
                    trial['weight_control']['changed'].pop()
                elif i==3:
                    trial['composition']['forms'][0]['scores']['after_augmented']['definition']['answered']-=1
                else:
                    trial['composition']['forms'][1]['margins']['Hermes'][0]=0
                with self.assertRaises(ValueError):
                    validate(self.parent,'0.7.0',self.entry,trial)

    # ------------------------=
    # FUNC: test_native
    # DESC: Decode unseen plain questions with longer chains, cycles, distractors and changed wording.
    # ------------------=
    def test_native(self):
        rng=random.Random(761884)
        cases=[]
        expected=[]
        ids=vocabulary('recall')
        for size in (3,10,18):
            names=['tag'+str(i) for i in rng.sample(range(100),size)]
            for template,question in [('{} implies {}','Does {} imply {}?'),('All {} are {}','Are all {} {}?')]:
                facts=[template.format(a,b) for a,b in zip(names,names[1:])]
                facts.extend([template.format(names[1],names[0]),template.format('foo','bar')])
                rng.shuffle(facts)
                for yes in (True,False):
                    x,y=names[::size-1] if yes else names[::-size+1]
                    cases.append([['. '.join(facts+[question.format(x,y)])]])
                    expected.append(ids['yes' if yes else 'no'])
        with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(self.cmd[1]),ARIAES_RECALL_BANK=str(self.cmd[2]),
                        ARIAES_RECALL_SHA256=self.entry['bank']):
            rows=run('recall',cases,quiet=True)['rows']
        self.assertEqual([r['class_id'] for r in rows if r['complete']],expected)

if __name__=='__main__':
    unittest.main()
