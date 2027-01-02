"""Exercise the candidate on frozen numeric decisions and independent dialogue sessions."""
from archive_paths import run_file
import json
import os
import unittest
from unittest.mock import patch

import numpy as np
from conversation_review import CASES
from chat import run
from simverb import PARENT, LOCK, ROOT, read, digest, paths, trial
from transfer12 import sheet, protocol
from measure12 import evaluate
from verbal import Lexicon, predict, causal_features
from verbal_study import PIN

STUDY = ROOT/'bench/results/candidate12'

class Candidate(unittest.TestCase):
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Bind this experiment to the local immutable parent and fitted readout.
    # ------------------=
    @classmethod
    def setUpClass(cls):
        cls.bank,cls.model = paths(PARENT)
        cls.lex = Lexicon(run_file(cls.model),PARENT['model'])
        if digest(STUDY/'candidate.json')!=read(STUDY/'transfer.json')['head']:
            raise ValueError('changed candidate weights')
        cls.head = read(STUDY/'candidate.json')
        cls.out = ROOT/'runs'/os.environ['INFINITY_BUILD_ID']
        cls.out.mkdir(exist_ok=True)
        print(cls.out,flush=True)

    # ------------------------=
    # FUNC: test_lock
    # DESC: Verify balanced test choices, independent stimuli, swap symmetry and actual runtime scores.
    # ------------------=
    def test_lock(self):
        self.assertEqual(digest(LOCK),PIN)
        rows,spec = trial()
        self.assertEqual(spec,read(LOCK))
        self.assertEqual(sum(y for _,y in rows),384)
        prior = read(STUDY/'study.json')['simverb']
        output = evaluate(self.lex,self.head,[q for q,_ in rows])
        np.testing.assert_allclose(output,prior['margins']['candidate'],rtol=1e-10,atol=1e-10)
        self.assertEqual(sum((2*y-1)*m>0 for (_,y),m in zip(rows,output,strict=True)),675)

    # ------------------------=
    # FUNC: test_symmetry
    # DESC: Check invariance to term order and sign reversal on swapping alternatives.
    # ------------------=
    def test_symmetry(self):
        w = self.head['weights']
        a = predict(self.lex,w,'Are speak and talk similar in meaning? A) Yes B) No.')
        b = predict(self.lex,w,'Are talk and speak similar in meaning? A) No B) Yes.')
        self.assertGreater(a,0)
        self.assertAlmostEqual(a,-b)
        self.assertIsNone(predict(self.lex,w,'What time is it?'))
        self.assertIsNone(predict(self.lex,w,'Are blixvzz and vroqusz similar in meaning?'))
        template = 'It was cold. Which is the more likely effect? A) {} B) {} Answer A or B.'
        args = ['The water froze.','The kettle boiled.']
        x = causal_features(self.lex,template.format(*args))
        y = causal_features(self.lex,template.format(*reversed(args)))
        self.assertTrue(np.isfinite(x).all() and np.any(x))
        np.testing.assert_allclose(x,-y,atol=1e-12)

    # ------------------------=
    # FUNC: test_unfamiliar
    # DESC: Replay all locked items and check a second seed for structural transfer after the code freeze.
    # ------------------=
    def test_unfamiliar(self):
        data = read(STUDY/'transfer.json')
        lock = data['protocol']
        rows = sheet(lock['seed'])
        self.assertEqual(protocol(rows,lock['seed']),lock)
        y = evaluate(self.lex,self.head,[q for _,q,_ in rows])
        np.testing.assert_allclose(y,data['margins']['candidate'],atol=1e-10)
        fresh = [(q,k) for g,q,k in sheet(401628519) if g in ('Supply chain','Signal network')]
        self.assertEqual(len(fresh),128)
        self.assertFalse({q for q,_ in fresh}&{q for _,q,_ in rows})
        m = evaluate(self.lex,self.head,[q for q,_ in fresh])
        self.assertTrue(all((2*k-1)*v>0 for (_,k),v in zip(fresh,m,strict=True)))

    # ------------------------=
    # FUNC: test_chat
    # DESC: Verify actual typed route, completion and isolation. Keep synthetic responses for separate review.
    # ------------------=
    def test_chat(self):
        scenarios = CASES+[
            ['My project is Willow.', '23 plus 19', 'Make that Beryl.',
             'Back to my project, make it Quartz.', 'What did I change my project to?'],
            ['What is my project?', 'Explain a queue.', 'Explain a stack.',
             'Return to the previous topic.', 'Give me an example.']]
        with patch.dict(os.environ,ARIAES_RECALL_MODEL=str(run_file(self.model)),
                        ARIAES_RECALL_BANK=str(self.bank/'core.bin'),ARIAES_RECALL_SHA256=PARENT['bank']):
            records = run('recall-chat',[[[q] for q in row] for row in scenarios],quiet=True)['rows']
        (self.out/'chat.json').write_text(json.dumps(records,indent=2)+'\n')
        old = read(ROOT/'bench/results/releases/0.11.0/conversation.json')['recall-chat']
        self.assertTrue(all(r['complete'] or not p['complete'] for r,p in zip(records[:16],old,strict=True)))
        self.assertEqual(records[15]['source'],'context')
        self.assertEqual([r['source'] for r in records[16:]],
                         ['memory','arithmetic','clarification','memory','memory',
                          'clarification','context','context','context','context'])

if __name__=='__main__':
    unittest.main()
