"""Recompute release evidence and exercise the CPU classifier with no prompt or choices."""
from archive_paths import run_file
import json
import os
import subprocess
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from unittest.mock import patch

import numpy as np
import torch
import depth
import induction
from standard import BIN, ROOT, read, digest, probe, audit, locked
from handwriting import digits
from induction_train import image_net
from versions import paths, validate

# ------------------------=
# FUNC: visual_check
# DESC: Verify native ten-class logits, independent data, invalid frames and sensitivity to pixel position.
# ------------------=
def visual_check(bank):
    meta=read(bank/'core.json')
    head=meta['language']
    state=ROOT/'runs'/head['build']/'meaning.pt'
    if digest(state)!=head['optimizer_sha256']:
        raise ValueError('changed visual parameters')
    command=[BIN/'assess',run_file(bank),bank/'core.bin',meta['sha256'],'pixels']
    images,y=digits('t10k')
    x=images.reshape(-1,196)
    train={v.tobytes() for v in digits('train')[0]}
    if any(row.tobytes() in train for row in x):
        raise ValueError('duplicate training image')
    torch.set_num_threads(2)
    net=image_net()
    net.load_state_dict(torch.load(state,weights_only=True,map_location='cpu')['image'])
    with torch.no_grad():
        expected=net(torch.tensor(x,dtype=torch.float32)/15).numpy()
    raw=subprocess.check_output(command,input=x.tobytes())
    logits=np.frombuffer(raw,dtype='<f4').reshape(len(x),10)
    gap=float(np.max(np.abs(expected-logits)))
    predictions=logits.argmax(1)
    correct=int((predictions==y).sum())
    if not gap<.0001 or not np.array_equal(predictions,expected.argmax(1)) or correct<9500:
        raise ValueError('visual inference mismatch')
    perm=np.random.default_rng(51829).permutation(196)
    randomized=subprocess.check_output(command,input=x[:,perm].tobytes())
    shuffled=int((np.frombuffer(randomized,dtype='<f4').reshape(len(x),10).argmax(1)==y).sum())
    if shuffled>=2000:
        raise ValueError('unexpected recognition after scrambling')
    for frame in [bytes(195),bytes([16])*196]:
        if subprocess.run(command,input=frame,capture_output=True).returncode==0:
            raise ValueError('accepted invalid frame')
    matrix=np.zeros((10,10),dtype=int)
    np.add.at(matrix,(y,predictions),1)
    return dict(build=bank.name,n=len(x),correct=correct,confusion=matrix.tolist(),permuted_correct=shuffled,
                overlap=0,max_error=gap,device='cpu',bank=meta['sha256'])

class Induction(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Bind the promoted checkpoint to the original comparison and locked assessment.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        data=read(ROOT/'artifacts/versions.json')
        cls.entry=data['versions']['0.5.0']
        cls.registry=dict(promoted='0.4.0',versions={'0.4.0':data['versions']['0.4.0']})
        path=ROOT/'bench/results/releases/0.5.0/assessment.json'
        if digest(path)!=cls.entry['evidence_sha256']:
            raise ValueError('changed evidence')
        cls.report=read(path)
        cls.sheets=induction.locked_forms()
        cls.bank,cls.model=paths(cls.entry)
        cls.cmd=[BIN/'assess',run_file(cls.model),cls.bank/'core.bin',cls.entry['bank']]

    # ------------------------=
    # FUNC: test_pixels
    # DESC: Publish full test-set confusion counts independently of the paired binary score.
    # ------------------=
    def test_pixels(self):
        result=visual_check(self.bank)
        folder=ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        folder.mkdir(exist_ok=True)
        (folder/'pixels.json').write_text(json.dumps(result,indent=2,allow_nan=False)+'\n')

    # ------------------------=
    # FUNC: test_gate
    # DESC: Verify full replay and reject lost evidence, substituted keys, reduced coverage and changed scores.
    # ------------------=
    def test_gate(self):
        with patch.object(depth,'locked_forms',return_value=depth.locked_forms()),patch.object(induction,'locked_forms',return_value=self.sheets):
            validate(self.registry,'0.5.0',self.entry,self.report)
            for i in range(5):
                trial=deepcopy(self.report)
                rows=trial['induction']['forms']
                if i==0:
                    del trial['induction']
                elif i==1:
                    rows.reverse()
                elif i==2:
                    rows[0]['scores']['after_assisted']['abstract']['answered']-=1
                elif i==3:
                    rows[2]['margins']['Hermes'][0]=0
                else:
                    rows[3]['margins']['after_unassisted']=[0.]*96
                with self.assertRaises(ValueError):
                    validate(self.registry,'0.5.0',self.entry,trial)

    # ------------------------=
    # FUNC: test_replay
    # DESC: Check every model margin, exclude tokenized overlap and test new lengths and reversed choices.
    # ------------------=
    def test_replay(self):
        prompts=[q for rows in self.sheets for _,q,_,_ in rows]
        margins=[x for trial in self.report['induction']['forms'] for x in trial['margins']['after_unassisted']]
        self.assertEqual(probe(self.cmd,'binary',prompts,1),margins)
        with tempfile.TemporaryDirectory(dir=ROOT/'runs') as path:
            self.assertEqual(audit(locked(Path(path)),prompts,self.report['bank'])['overlap'],0)
        a='a b a c d c d e f g h f g'
        qs=[]
        for b in ['2 7 2 1 4 1 4 5 9 3 6 9 3','2 7 2 1 4 1 4 5 9 3 6 3 9']:
            for choices in ['A) Yes B) No','A) No B) Yes']:
                qs.append(f'Are {a} and {b} isomorphic? {choices}')
        self.assertEqual([v>0 for v in probe(self.cmd,'binary',qs,1)],[True,False,False,True])

if __name__=='__main__':
    unittest.main()
