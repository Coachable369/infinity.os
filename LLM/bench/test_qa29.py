"""Check answer order, omissions, human ranks and invalid data on synthetic observations."""
from unittest import TestCase
from qa29_score import scores,empirical


class IndependentScoring(TestCase):
    # ------------------------=
    # FUNC: test_rank
    # DESC: Preserve observed ties and reject extrapolation into an unsupported upper tail.
    # ------------------=
    def test_rank(self):
        hist=[[0,20],[1,10],[2,10]]
        self.assertEqual(empirical(hist,1,5)['percentile'],62.5)
        self.assertTrue(empirical(hist,4,5)['outside_observed_range'])

    # ------------------------=
    # FUNC: test_orders
    # DESC: Do not award credit for choosing a single label or selecting every knowledge option.
    # ------------------=
    def test_orders(self):
        keys=[['knowledge',g,i,i%2,(i%2)^int(i>=5)] for g in range(32) for i in range(10)]
        keys+=[[t,i%4,i,s,s] for t in ('story','language') for i in range(160) for s in (0,1)]
        norms={'all':dict(hist=[[-1,15],[0,4],[1,2]],indices=list(range(32)))}
        result=scores(keys,norms,[1-2*s for _,_,_,s,k in keys[:320]]+[1]*640)
        self.assertEqual(result['knowledge']['all']['raw'],0)
        self.assertEqual(result['knowledge']['selected'],320)
        self.assertEqual(scores(keys,norms,[0]*960)['knowledge']['selected'],0)
        self.assertEqual(result['language']['both'],0)
        self.assertEqual(result['story']['raw'],160)
        answers=[1-2*k for _,_,_,_,k in keys]
        perfect=scores(keys,norms,answers)
        self.assertEqual(perfect['story']['both'],160)
        self.assertEqual(perfect['knowledge']['all']['raw'],160)
        with self.assertRaises(ValueError):
            scores(keys,norms,answers[:-1])
        with self.assertRaises(ValueError):
            scores(keys,norms,[float('nan')]*960)
