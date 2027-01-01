"""Behavioral checks against the pinned, opt-in NSG candidate."""
import unittest
from nsg import *

class Semantics(unittest.TestCase):
    @classmethod
    # ------------------------=
    # FUNC: setUpClass
    # DESC: Use pinned arrays without mutating the promoted model.
    # ------------------=
    def setUpClass(cls):
        cls.engine=Grounding(models())

    # ------------------------=
    # FUNC: test_scope
    # DESC: Distinguish passive voice, direction, denial, condition and correlation.
    # ------------------=
    def test_scope(self):
        for story,expected in [
            ('Rio was powered by Ada. Does Ada power Rio?',True),
            ('Ada is not above Rio. Is Ada above Rio?',False),
            ('Ada precedes Rio and Rio precedes Fen. Is Ada before Fen?',True),
            ('If Ada is wet, Rio feeds Fen. Does Rio feed Fen?',None),
            ('Rio coincides with Fen. Does Rio cause Fen?',None),
            ('Ada is wet. If Ada is wet, Rio feeds Fen. Does Rio feed Fen?',True),
            ('Ada is below Rio. Actually, Ada is above Rio. Is Ada above Rio?',True)]:
            with self.subTest(story=story):
                d=self.engine.parse(story)
                self.assertEqual(infer(d.scene).value,expected,d.scene)

    # ------------------------=
    # FUNC: test_reference
    # DESC: Carry explicit antecedents across turns and decline multiply bound pronouns.
    # ------------------=
    def test_reference(self):
        a=self.engine.parse('Mia is a doctor. Rio is a robot.')
        b=self.engine.parse('She opened Rio.',a)
        self.assertEqual(b.refs,[('she','mia')])
        self.assertFalse(a.scene.edges)
        self.assertTrue(self.engine.parse('Tia is a doctor. She opened Rio.',a).unresolved)
        self.assertFalse(self.engine.parse('She opened Rio.').scene.edges)

    # ------------------------=
    # FUNC: test_limits
    # DESC: Use cross-window evidence, fail explicitly on overflow.
    # ------------------=
    def test_limits(self):
        d=self.engine.parse('Ada is above Rio. '+'Fen is a robot. '*30+'Is Ada above Rio?')
        self.assertTrue(infer(d.scene).value)
        with self.assertRaises(ValueError):
            self.engine.parse('Word '*513)

    # ------------------------=
    # FUNC: test_nested
    # DESC: Preserve the antecedent of an embedded relative.
    # ------------------=
    def test_nested(self):
        d=self.engine.parse('Ada, which feeds Rio, precedes Fen. Is Ada before Fen?')
        self.assertTrue(infer(d.scene).value,d.scene)
