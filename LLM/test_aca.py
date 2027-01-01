"""Typed behavioral checks for the CPU arbitration profile."""
import unittest
from aca_graph import Branches,Language,equivalent
from nsg import models

class GraphChecks(unittest.TestCase):
    # ------------------------=
    # FUNC: test_branches
    # DESC: Branches are independent, bounded and cannot invent resolutions to ambiguity.
    # ------------------=
    def test_branches(self):
        pair=models()
        pool=Branches(Language(pair),pair)
        rows=pool.candidates('Tess is slower than Lia. Is Lia faster than Tess?')
        self.assertTrue(rows[0].result.value)
        self.assertEqual(rows[0].discourse.scene.query.kind,'faster')
        self.assertTrue(rows[0].audit()['proof'])
        self.assertLessEqual(len(rows),5)
        self.assertIsNot(rows[0].discourse,rows[1].discourse)
        self.assertFalse(pool.cache)
        with self.assertRaises(ValueError):
            pool.candidates('Hi',budget=6)
        amb=pool.candidates('Guy is a doctor. Leo is a writer. He owns Ted. Does Leo own Ted?')
        self.assertFalse(any(c.viable for c in amb))
