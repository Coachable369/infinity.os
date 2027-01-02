"""Regression checks for the assisted release and its immutable predecessor."""
import unittest
from qa14_base import resolve
from pose_audit import TRANSITION, verify_transition
from pose_release import open_verified


class PoseRelease(unittest.TestCase):
    # ------------------------=
    # FUNC: test_identity
    # DESC: Reject partial deployment, unexpected drift and a mismatched worker.
    # ------------------=
    def test_identity(self):
        before={key:a for key,(a,b) in TRANSITION.items()}
        after={key:b for key,(a,b) in TRANSITION.items()}
        for key in before:
            with self.assertRaises(ValueError):
                verify_transition(before,{**after,key:before[key]})
        with self.assertRaises(ValueError):
            verify_transition(dict(before,extra='a'),dict(after,extra='b'))
        _,active=resolve('0.13.0')
        with self.assertRaises(ValueError):
            open_verified(dict(active,worker='0'*64))

    # ------------------------=
    # FUNC: test_resolution
    # DESC: Preserve the guarded training records and validate the actual selected code and worker.
    # ------------------=
    def test_resolution(self):
        _,previous=resolve('0.12.0')
        _,active=resolve('0.13.0')
        self.assertEqual(previous['profile'],active['profile'])
        self.assertEqual(previous['pair'],active['pair'])
        self.assertEqual(active['parent'],previous['version'])
        with self.assertRaises(ValueError):
            open_verified(dict(active,sources={}))
