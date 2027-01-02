"""Behavioral checks for native CPU inference, model identity and matched scoring."""
from archive_paths import run_file
import json
import unittest

from matched import RESULTS, ROOT, digest, evaluate, fingerprint, lexical, margins, panel
from cognitive import SUFFIX
from recall_transfer import audit, contrasts
from cognition import fingerprint as corpus_digest
from recall import continuation

class Matched(unittest.TestCase):
    # ------------------------=
    # FUNC: test_weights
    # DESC: Verify both compressed checkpoints and successive banks against their training records.
    # ------------------=
    def test_weights(self):
        parent = ROOT/'artifacts/cognition'
        child = ROOT/'artifacts/recall'
        params = json.loads((child/'training.json').read_bytes())
        bank = json.loads((child/'core.json').read_bytes())
        self.assertEqual(params['parent'],digest(run_file(parent)))
        self.assertEqual(params['train_sha256'],corpus_digest(continuation()[3]))
        self.assertEqual(params['sha256'],digest(run_file(child)))
        self.assertEqual(params['sha256'],bank['backbone_sha256'])
        self.assertEqual(bank['parent_sha256'],(parent/'core.sha256').read_text().strip())
        self.assertEqual(bank['sha256'],(child/'core.sha256').read_text().strip())
        self.assertEqual(bank['updated'],512)
        self.assertGreater(min(bank['route_tokens']),0)
        self.assertEqual(sum(bank['route_tokens']),bank['train_tokens'])
        self.assertGreater(bank['gain'],0)
        self.assertEqual(params['device'],bank['device'])
        self.assertEqual(bank['device'],'cpu')

    # ------------------------=
    # FUNC: test_locked_panel
    # DESC: Run both actual neural generations and replay all three decisions from independent evidence.
    # ------------------=
    def test_locked_panel(self):
        tasks,norms = panel()
        prompts = [p for t in tasks for p in t.prompts]
        self.assertEqual((len(tasks),len(prompts)),(61,576))
        self.assertEqual(audit(),576+304+252)
        ref = json.loads((RESULTS/'hermes.json').read_bytes())
        self.assertEqual(ref['sha256'],fingerprint(prompts))
        hermes = [a-b for a,b in ref['logits']]
        tools = lexical(prompts)
        for mode,file in [('cognitive','before'),('recall','after')]:
            data = json.loads((RESULTS/(file+'.json')).read_bytes())
            self.assertEqual(data['prompts_sha256'],ref['sha256'])
            self.assertEqual(data['hermes_build'],ref['build'])
            self.assertEqual(data['support'],list(tools))
            raw = margins(mode,prompts)
            assisted = [s or x for s,x in zip(tools,raw,strict=True)]
            for key,values in [('hermes',hermes),('unassisted',raw),('assisted',assisted)]:
                self.assertEqual(evaluate(tasks,norms,values),data[key])
        self.assertFalse(evaluate(tasks,norms,[0]*len(prompts))['target_met'])
        with self.assertRaises(ValueError):
            evaluate(tasks,norms,hermes+[0])

    # ------------------------=
    # FUNC: test_isolation
    # DESC: Reversing native query order or inserting oversized requests must not alter other logits.
    # ------------------=
    def test_isolation(self):
        prompts = [q+SUFFIX for g,q,_ in contrasts() if g=='short']
        for mode in ['recall','recall-dense']:
            a = margins(mode,prompts)
            b = margins(mode,['x'*513]+prompts[::-1])
            self.assertEqual(b,[0]+a[::-1])
            self.assertGreater(sum(p>0 and n<0 for p,n in zip(a[::2],a[1::2])),16)
        self.assertEqual(lexical([prompts[0],prompts[1],'x'*513]),(1,-1,0))

if __name__=='__main__':
    unittest.main()
