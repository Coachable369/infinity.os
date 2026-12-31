"""Statistical, integrity and behavioral controls for the human comparison."""
import json
import unittest
from human import rank, score, decide, evaluate, REFERENCE, THRESHOLD
from human_data import load_study, load_vocabulary, calibrate


class Controls(unittest.TestCase):
    # ------------------------=
    # FUNC: test_tenfold
    # DESC: Check an inclusive integer threshold, the perfect tie and out-of-range inputs.
    # ------------------=
    def test_tenfold(self):
        from generalization import comparison, cases
        self.assertTrue(comparison(110,100,10)['tenfold'])
        self.assertFalse(comparison(110,100,11)['tenfold'])
        self.assertFalse(comparison(10,10,10)['tenfold'])
        self.assertIsNone(comparison(10,10,2)['ratio'])
        with self.assertRaises(ValueError):
            comparison(10,11,0)
        rows=cases()
        self.assertEqual(len({r['prompt'] for r in rows}),120)
        for i in range(4):
            self.assertEqual(sum(r['key']==i for r in rows),30)


    # ------------------------=
    # FUNC: test_transfer
    # DESC: Check the contest ceiling, independent trial boundaries and unseen query structure.
    # ------------------=
    def test_transfer(self):
        from transfer_cpu import contest, trials, HERE
        from human_hermes import fingerprint
        rows,hist = contest(False)
        self.assertEqual((len(rows),sum(hist.values()),hist[150]),(25,17047,6))
        self.assertTrue(rank(hist,150,150)['lower_bound_reaches_target'])
        self.assertFalse(rank(hist,144,150)['lower_bound_reaches_target'])
        sample = trials()
        self.assertEqual(len(sample),192)
        for group,turns,options,key,_ in sample:
            self.assertIn(key,range(len(options)))
            self.assertEqual(len(turns),3 if group in ('delayed','reorder') else 1)
        inputs = ['\t'.join(turns) for _,turns,*_ in rows+sample]
        ref=json.loads((HERE/'results/transfer_cpu/hermes.json').read_bytes())
        self.assertEqual(fingerprint(inputs),ref['sha256'])
        self.assertEqual(len(set(inputs)),len(ref['logits']))
        self.assertTrue(all(len(row)==5 for row in ref['logits']))


    # ------------------------=
    # FUNC: test_midrank
    # DESC: Check ties, endpoint handling, near-threshold rounding and conservative acceptance.
    # ------------------=
    def test_midrank(self):
        self.assertAlmostEqual(THRESHOLD,.998650101968,places=10)
        self.assertEqual(rank({1:1,2:8,3:1},2,3)['norm_score'],100)
        self.assertIsNone(rank({1:1,2:8,3:1},0,3)['norm_score'])
        self.assertIsNone(rank({1:1,2:8,3:1},4,4)['norm_score'])
        self.assertFalse(rank({1:3187,2:5,3:2},2,3)['point_reaches_target'])
        self.assertFalse(rank({1:399,2:1},2,2)['lower_bound_reaches_target'])
        self.assertTrue(rank({1:9999,2:1},2,2)['lower_bound_reaches_target'])

    # ------------------------=
    # FUNC: test_invalid
    # DESC: Reject inconsistent study keys, uneven input sizes and nonfinite predictions.
    # ------------------=
    def test_invalid(self):
        with self.assertRaises(ValueError):
            calibrate([dict(a='1,2,3',s='3'),dict(a='1',s='-1')],'',[1,2,3])
        for evidence in [[1,2],[float('nan')]*8,[float('inf')]*8]:
            with self.assertRaises(ValueError):
                decide('V',evidence)
        with self.assertRaises(ValueError):
            evaluate([],{},[],dict(sha256='0',logits=[]))

    # ------------------------=
    # FUNC: test_decisions
    # DESC: Confirm unique-best selection, abstentions and independent selection masks.
    # ------------------=
    def test_decisions(self):
        self.assertEqual(decide('pairs',[-1]*8+[1,2]),9)
        self.assertIsNone(decide('pairs',[-1]*8+[1,1]))
        self.assertIsNone(decide('pairs',[-1]*10))
        self.assertEqual(decide('M',[1,-1,1,0,0,0,0,1]),133)

    # ------------------------=
    # FUNC: test_calibration
    # DESC: Validate all human totals and the attainable score ranges without model outputs.
    # ------------------=
    def test_calibration(self):
        tasks,norms=load_study()
        pairs,norms['pairs']=load_vocabulary()
        self.assertEqual([sum(hist.values()) for hist in norms.values()],[3194]*5+[12173])
        self.assertEqual(sum(len(task.prompts) for task in tasks+pairs),602)
        best=score(tasks+pairs,norms,[task.key for task in tasks+pairs])
        self.assertEqual([best[k]['raw'] for k in norms],[29,26,26,81,55,45])
        self.assertTrue(best['total']['outside_observed_range'])
        self.assertFalse(best['pairs']['point_reaches_target'])
        choices=[0]*len(tasks)+[None]*len(pairs)
        choices[-1]=(pairs[-1].key+1)%10
        low=score(tasks+pairs,norms,choices)
        self.assertEqual(low['total']['raw'],0)
        self.assertTrue(low['R']['constant_response'])
        self.assertFalse(best['R']['constant_response'])
        self.assertEqual(best['R']['selected'],26)
        self.assertEqual(low['pairs']['raw'],-.35)
        self.assertEqual(low['pairs']['skipped'],44)

    # ------------------------=
    # FUNC: test_blind
    # DESC: Ensure changing scoring keys cannot change model decisions, including for unsupported items.
    # ------------------=
    def test_blind(self):
        from dataclasses import replace
        tasks,norms=load_study()
        pairs,norms['pairs']=load_vocabulary()
        items=tasks+pairs
        prompts=[p for item in items for p in item.prompts]
        ref=json.loads(REFERENCE.read_bytes())
        baseline=evaluate(items,norms,prompts,ref)
        changed=[replace(t,key=(t.key+1)%10 if t.section=='pairs' else ((t.key<<1)&255)|(t.key>>7)) for t in items]
        alt=evaluate(changed,norms,prompts,ref)
        self.assertEqual(baseline['decisions'],alt['decisions'])
        self.assertNotEqual(baseline['scores'],alt['scores'])


if __name__=='__main__':
    unittest.main()
