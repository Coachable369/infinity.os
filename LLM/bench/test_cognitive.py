"""Focused behavioral checks for the two continued CPU checkpoints and their evaluation."""
from archive_paths import run_file
import json
import unittest

from cognitive import clean_cohorts, load_study, load_vocabulary, ROOT, cases, fresh, compare, margins, SUFFIX, words
from cognition import FIRST, corpus, fingerprint, digest
import numpy as np
import torch
from cognitive_bank import unpack, pack, WIDTH, EXPERTS, HIDDEN


class Cognitive(unittest.TestCase):
    # ------------------------=
    # FUNC: test_rescoring
    # DESC: Verify the independent subtotal builder exactly reproduces every unfiltered histogram.
    # ------------------=
    def test_rescoring(self):
        tasks,norms = load_study()
        pairs,norms['pairs'] = load_vocabulary()
        tasks += pairs
        self.assertEqual(clean_cohorts(tasks,set(range(len(tasks)))),norms)

    # ------------------------=
    # FUNC: test_signed_packing
    # DESC: Check that row scales and alternating signed nibbles survive a second training pass.
    # ------------------=
    def test_signed_packing(self):
        raw = torch.arange(-15,17,dtype=torch.float32).view(4,8)
        raw[2].zero_()
        blob,expected = pack(raw)
        self.assertTrue(torch.equal(unpack(blob,4,8),expected))
        self.assertTrue(np.isfinite(expected.numpy()).all())

    # ------------------------=
    # FUNC: test_checkpoints
    # DESC: Require agreement between actual CPU checkpoints, ordered training inputs and parent identities.
    # ------------------=
    def test_checkpoints(self):
        prev = ROOT/'artifacts/general'
        for folder in [FIRST,ROOT/'artifacts/cognition']:
            model = json.loads((folder/'training.json').read_bytes())
            core = json.loads((folder/'core.json').read_bytes())
            before = json.loads((prev/'core.json').read_bytes())
            self.assertEqual(model['parent'],digest(run_file(prev)))
            self.assertEqual(core['parent_sha256'],before['sha256'])
            self.assertEqual(core['backbone_sha256'],digest(run_file(folder)))
            self.assertEqual(model['train_sha256'],fingerprint(corpus(folder!=FIRST)[3]))
            self.assertEqual(core['updated'],EXPERTS)
            self.assertEqual(core['expert_parameters'],2*EXPERTS*WIDTH*HIDDEN)
            self.assertEqual(sum(core['route_tokens']),core['train_tokens'])
            self.assertGreater(min(core['route_tokens']),0)
            self.assertGreater(core['gain'],0)
            prev = folder

    # ------------------------=
    # FUNC: test_paired_controls
    # DESC: A constant answer cannot pass a contrast pair, and empty evidence earns no points.
    # ------------------=
    def test_paired_controls(self):
        seen = set()
        for trial in [list(cases()),list(fresh())]:
            for _,p,_ in trial:
                key = tuple(words(p+SUFFIX,True))
                self.assertNotIn(key,seen)
                seen.add(key)
            for value in [-1,0,1]:
                for r in compare(trial,[value]*len(trial)).values():
                    self.assertEqual(r['correct']*2,r['n'] if value else 0)
                    self.assertEqual(r['pairs_correct'],0)

    # ------------------------=
    # FUNC: test_isolated_inference
    # DESC: Require counterfactual discrimination and reset after an unsupported request.
    # ------------------=
    def test_isolated_inference(self):
        for mode in ['cognitive-dense','cognitive']:
            q = 'Is red first in red blue green?'+SUFFIX
            other = 'Is blue first in red blue green?'+SUFFIX
            a,b,c,d = margins(mode,[q,'a'*513,other,q])
            self.assertEqual(a,d)
            self.assertGreater(a,0)
            self.assertEqual(b,0)
            self.assertLess(c,0)


if __name__=='__main__':
    unittest.main()
