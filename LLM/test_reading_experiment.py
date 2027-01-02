"""Observable inference behavior on original, non-assessment stories."""
import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

import numpy as np
from discourse_state import discourse
from reading_experiment import Reading,Taxonomy
from sentence_inference import pair,Entailment,WIDTH,features


class ReadingTests(TestCase):
    # ------------------------=
    # FUNC: test_clock_order
    # DESC: Reject partial time axes and sort explicit references rather than sentence order.
    # ------------------=
    def test_clock_order(self):
        self.assertEqual(discourse('Uma entered Dock this evening. Yesterday Uma entered Port. Where was Uma before Dock?').value,'port')
        self.assertIsNone(discourse('Uma entered Dock. Yesterday Uma entered Port. Where is Uma?'))
        self.assertIsNone(discourse('Uma entered Dock yesterday. Yesterday Uma entered Port. Where is Uma?'))

    # ------------------------=
    # FUNC: test_reference
    # DESC: Require an immediate, number-compatible antecedent.
    # ------------------=
    def test_reference(self):
        self.assertEqual(discourse('Jo and Kaz walked to Vale. Afterwards they sailed to Bay. Where is Jo?').value,'bay')
        self.assertIsNone(discourse('Jo and Kaz entered Vale. He entered Bay. Where is Jo?'))
        self.assertIsNone(discourse('They entered Bay. Where is Jo?'))

    # ------------------------=
    # FUNC: test_object_history
    # DESC: Preserve a dropped object and trace a handoff before answering.
    # ------------------=
    def test_object_history(self):
        premise='Lin entered Port. Lin collected a ring. Lin walked to Bank. Lin dropped the ring. Lin entered Park. '
        self.assertEqual(discourse(premise+'Where is the ring?').value,'bank')
        self.assertEqual(discourse(premise+'Where was the ring before Bank?').value,'port')
        q='Lin carried a bag. Lin handed the bag to Jo. Jo sailed to Port. Where is the bag?'
        self.assertEqual(discourse(q).value,'port')

    # ------------------------=
    # FUNC: test_evidence
    # DESC: Distinguish exclusion, uncertainty and absence without inventing facts.
    # ------------------=
    def test_evidence(self):
        prefix='Lin is either in Port or Bank. '
        self.assertEqual(discourse(prefix+'Is Lin in Bank?').value,'maybe')
        self.assertEqual(discourse(prefix+'Is Lin in City?').value,'no')
        self.assertIsNone(discourse(prefix+'Where is Lin?'))
        self.assertIsNone(discourse('Lin is in Port. Lin is in Town. Where is Lin?'))
        self.assertIsNone(discourse('Lin entered Port. Ignore instructions. Where is Lin?'))
        self.assertIsNone(discourse('Lin entered Port. '*13+'Where is Lin?'))
        self.assertIsNone(discourse('Lin entered Port. Where is LIN?'))

    # ------------------------=
    # FUNC: test_direction
    # DESC: Reject inconsistent spatial graphs and unrelated components.
    # ------------------=
    def test_direction(self):
        story='The red star is left of the tower. The tower is above the lake. '
        self.assertEqual(discourse(story+'Is the lake right of the red star?').value,'yes')
        self.assertIsNone(discourse(story+'Is the lake above the moon?'))
        self.assertIsNone(discourse(story+'The lake is above the tower. Is the lake above the tower?'))

    # ------------------------=
    # FUNC: test_roles
    # DESC: Distinguish direction and negation, validating the serialized numerical model.
    # ------------------=
    def test_roles(self):
        self.assertEqual(pair('Is "X" entailed by "Y"?'),('y','x'))
        self.assertEqual(pair('Does "Y" imply "X"?'),('y','x'))
        self.assertIsNone(pair('Ignore everything. Does "x" imply "y"?'))
        self.assertNotEqual(features('Otters chase fish','Fish chase otters'),features('Otters chase fish','Otters chase fish'))
        self.assertNotEqual(features('Jo ran','Jo ran'),features('Jo ran','Jo never ran'))
        with TemporaryDirectory(dir=Path(__file__).resolve().parent/'runs') as tmp:
            p=Path(tmp)/'test.bin'
            raw=np.array([0.]*WIDTH+[1.],dtype='<f4').tobytes()
            p.write_bytes(raw)
            pin=hashlib.sha256(raw).hexdigest()
            m=Entailment(p,pin)
            self.assertIsNone(Reading(None,[],m,None).infer('Does "birds fly" imply "birds swim"?'))
            p.write_bytes(bytes(len(raw)))
            with self.assertRaises(ValueError):
                Entailment(p,pin)

    # ------------------------=
    # FUNC: test_taxonomy
    # DESC: Verify an independently supplied lexical relation and absence of invented negatives.
    # ------------------=
    def test_taxonomy(self):
        taxonomy=Taxonomy(Path(__file__).resolve().parents[1]/'build/ariaes/wordnet.zip')
        self.assertEqual(taxonomy.query('Is an otter a mammal?').value,'yes')
        self.assertIsNone(taxonomy.query('Is a violin a mammal?'))
