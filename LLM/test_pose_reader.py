"""Behavioral checks for eligibility, bounded evidence and frame integrity."""
from unittest import TestCase
from unittest.mock import patch
import math
from pose_reader import FRAME, parse_views, review


class PoseContract(TestCase):
    # ------------------------=
    # FUNC: test_operands
    # DESC: Preserve all samples and map both option orders to one physical question.
    # ------------------=
    def test_operands(self):
        left='/'.join(['.xyz'*3]*12)
        right='/'.join(['zyx.'*3]*12)
        stem=f'Is this the same object after rotation? {left} vs {right}? '
        inputs=bytes([0,1,2,3])*36+bytes([3,2,1,0])*36
        self.assertEqual(parse_views(stem+'A) Yes B) No.'),(1,inputs))
        self.assertEqual(parse_views(stem+'A) No B) Yes.'),(-1,inputs))
        for invalid in [stem+'A) Yes B) No.\n',stem+'A) Yes B) Maybe',
                        stem.replace('same','not the same')+'A) Yes B) No.',
                        stem.replace('rotation','reflection')+'A) Yes B) No.',
                        stem.replace(left,left[:-1])+'A) Yes B) No.',
                        stem.replace(left,left+' '+left)+'A) Yes B) No.']:
            self.assertIsNone(parse_views(invalid))

    # ------------------------=
    # FUNC: test_review
    # DESC: Reject uncorroborated changes, malformed frames and nonfinite evidence.
    # ------------------=
    def test_review(self):
        with patch('pose_reader.subprocess.check_output') as worker:
            worker.return_value=FRAME.pack(4,-1,1.25,1.5,1.25)
            self.assertEqual(review('checkpoint',[bytes(288)])[0][2],1.25)
            for frame in (b'',FRAME.pack(1,-1,1.5,0,0),FRAME.pack(4,-1,1,1.25,1),
                          FRAME.pack(4,-1,1.5,1.5,math.nan),FRAME.pack(4,-3,1.5,1.5,1.5),
                          FRAME.pack(4,1,-1.5,1.5,1.5)):
                worker.return_value=frame
                with self.assertRaises(ValueError):
                    review('checkpoint',[bytes(288)])
