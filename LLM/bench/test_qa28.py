"""Verify scale boundaries and strict paired scoring without using confirmation labels."""
import unittest
from index_resolution import resolution
from qa28_compare import summarize


class TargetChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_boundary
    # DESC: Detect sparse or tied ceilings without scaling a perfect raw score into a claim.
    # ------------------=
    def test_boundary(self):
        a=resolution({0:3193,71:1},73)
        self.assertFalse(a['resolvable'])
        self.assertEqual(a['highest_finite'],154.06)
        self.assertTrue(all(x['norm_score'] is None for x in a['upper_tail'][-2:]))
        self.assertTrue(resolution({0:3193,71:1},73,145)['resolvable'])
        self.assertFalse(resolution({0:3193,71:100},73,145)['resolvable'])

    # ------------------------=
    # FUNC: test_paired
    # DESC: Reject dropped orders, invalid margins and a constant-choice strategy.
    # ------------------=
    def test_paired(self):
        order=[[i,b] for i in range(400) for b in (0,1)]
        self.assertEqual(summarize([1.]*800,order)['both'],0)
        self.assertEqual(summarize([1.,-1.]*400,order)['both'],400)
        self.assertEqual(summarize([0.,-1.]*400,order)['answered'],400)
        with self.assertRaises(ValueError):
            summarize([1.]*800,order[:-1]+[order[0]])
        with self.assertRaises(ValueError):
            summarize([float('nan')]*800,order)
