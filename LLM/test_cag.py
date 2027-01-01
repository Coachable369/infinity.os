"""Behavioral probes for the research-only grounded reader."""
import unittest
from dataclasses import replace
import numpy as np
from cag import Frame,same_law


class Representation(unittest.TestCase):
    # ------------------------=
    # FUNC: test_roles
    # DESC: Preserve algebra across names and argument order without treating inverses as equivalent.
    # ------------------=
    def test_roles(self):
        a = Frame('relay',law='3*(u-v)',roles=('u','v'))
        b = Frame('timing',law='3*delay-3*offset',roles=('delay','offset'))
        self.assertTrue(same_law(a,b))
        self.assertFalse(same_law(a,replace(b,roles=b.roles[::-1])))
        self.assertEqual(a.encode().shape,(128,))
        np.testing.assert_array_equal(a.encode(),replace(a,provenance='report',confidence=.2).encode())
        self.assertAlmostEqual(np.linalg.norm(a.encode()),1,places=5)

    # ------------------------=
    # FUNC: test_bounds
    # DESC: Reject invalid quantities, singular denominators and executable inputs.
    # ------------------=
    def test_bounds(self):
        for law in ('1/(u-v)','u**v','u/0','u[1]','open(x)','u.y','min(u,v,bad=1)','v+'*100+'v'):
            with self.assertRaises(ValueError):
                Frame('case',law=law,roles=('u','v'))
        with self.assertRaises(ValueError):
            Frame('case',quantities=(('height',float('nan'),'m'),))

    # ------------------------=
    # FUNC: test_direction
    # DESC: Distinguish actors and evidence from the surface description.
    # ------------------=
    def test_direction(self):
        a = Frame('storm',properties=('wet',),ancestors=('event',),relations=(('rain','causes','flood'),))
        self.assertFalse(np.array_equal(a.encode(),replace(a,relations=(('flood','causes','rain'),)).encode()))
