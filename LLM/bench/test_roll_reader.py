"""Behavioral checks for optional CPU geometry review."""
import math
import unittest
from unittest.mock import patch
from qa14_base import ROOT
from roll_reader import compare,validate,FRAME
from reading_cli import run


class RotationEvidence(unittest.TestCase):
    # ------------------------=
    # FUNC: test_bounds
    # DESC: Accept supported changes in either direction and unchanged parent results.
    # ------------------=
    def test_bounds(self):
        for row in [(4,-1,math.log(5.4),.9,1),(4,1,math.log(.06),.01,2),(0,1,1,0,0)]:
            validate(row)
        for row in [(3,-1,math.log(5.4),.9,1),(4,1,math.log(.06),.01,1),
                    (4,-1,math.log(3),.5,0),(4,-1,1,.9,1),(0,1,-1,.1,1),
                    (4,1,1,math.nan,1),(4,1,1,-.1,1),(4,1,1,.8,5)]:
            with self.subTest(row=row),self.assertRaises(ValueError):
                validate(row)

    # ------------------------=
    # FUNC: test_reject_before_execution
    # DESC: Fail closed on wrong digests, missing evidence and shape or batch violations.
    # ------------------=
    def test_reject_before_execution(self):
        with patch('roll_reader.digest',return_value='a'*64),patch('roll_reader.subprocess.check_output') as call:
            for frames in [[],[bytes(287)],[bytes(288)]*16385,[bytes(288)]]:
                with self.assertRaises(ValueError):
                    compare(None,frames,'b'*64)
            call.assert_not_called()
        with self.assertRaises(ValueError):
            list(run(None,None,[],roll_sha256='a'*64))

    # ------------------------=
    # FUNC: test_worker_protocol
    # DESC: Check binary ordering, exact record counts and rejection of corrupt floating-point evidence.
    # ------------------=
    def test_worker_protocol(self):
        pin='a'*64
        with patch('roll_reader.digest',return_value=pin),patch('roll_reader.subprocess.check_output') as call:
            call.return_value=FRAME.pack(0,1,1,0,0)+FRAME.pack(0,-2,-2,0,0)
            self.assertEqual([r[2] for r in compare(None,[bytes(288)]*2,pin)],[1,-2])
            for data in [b'',call.return_value,FRAME.pack(4,1,math.inf,.8,2)]:
                call.return_value=data
                with self.assertRaises(ValueError):
                    compare(None,[bytes(288)],pin)
